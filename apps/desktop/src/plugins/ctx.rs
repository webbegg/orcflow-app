//! `ctx`, the table a plugin's `activate` receives: everything a plugin can reach.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use rune::Keybind;
use rune_luau::Data;
use rune_luau::mlua::{self, FromLua, Function, Lua, Table, Value};
use serde_json::Value as Json;

use super::{Contribs, PluginCommand, PluginStore, Request};

/// What one plugin's bindings reach.
pub(super) struct Bindings {
    pub plugin: String,
    pub contribs: Rc<RefCell<Contribs>>,
    pub store: Rc<RefCell<PluginStore>>,
    pub requests: Rc<RefCell<Vec<Request>>>,
}

fn fail(msg: String) -> mlua::Error {
    mlua::Error::runtime(msg)
}

impl Bindings {
    /// Calls the entry module's `activate(ctx)`, if it has one.
    pub fn activate(&self, lua: &Lua, module: &Table) -> mlua::Result<()> {
        let Some(activate) = module.get::<Option<Function>>("activate")? else { return Ok(()) };
        activate.call::<()>(self.ctx(lua)?)
    }

    fn ctx(&self, lua: &Lua) -> mlua::Result<Table> {
        let ctx = lua.create_table()?;

        let (plugin, contribs) = (self.plugin.clone(), self.contribs.clone());
        let add_command = lua.create_function(move |_, (_this, spec): (Value, Table)| {
            let id: String = spec.get("id")?;
            let prefix = format!("{plugin}.");
            if !id.starts_with(&prefix) || id.len() == prefix.len() {
                return Err(fail(format!("command id {id:?} must start with \"{prefix}\"")));
            }
            let title: String = spec.get("title")?;
            let run: Function = spec.get("run")?;
            let keybind = match spec.get::<Option<String>>("keybind")? {
                None => None,
                Some(k) => Some(k.parse::<Keybind>().map_err(|e| fail(format!("keybind {k:?}: {e}")))?),
            };
            let mut c = contribs.borrow_mut();
            if c.commands.iter().any(|x| x.id == id) {
                return Err(fail(format!("command {id:?} was already added")));
            }
            c.commands.push(PluginCommand { id: intern(&id), title, keybind, run });
            Ok(())
        })?;
        ctx.set("AddCommand", add_command)?;

        let requests = self.requests.clone();
        let toast = lua.create_function(move |_, (_this, title, body): (Value, String, Option<String>)| {
            requests.borrow_mut().push(Request::Toast { title, body: body.unwrap_or_default() });
            Ok(())
        })?;
        ctx.set("Toast", toast)?;

        let store = self.store.clone();
        let get = lua.create_function(move |lua, (_this, key): (Value, String)| {
            let value = store.borrow().get(&key).map_or(Data::Nil, |v| data(&v));
            mlua::IntoLua::into_lua(value, lua)
        })?;
        ctx.set("Get", get)?;

        let store = self.store.clone();
        let set = lua.create_function(move |lua, (_this, key, value): (Value, String, Value)| {
            if matches!(value, Value::Function(_) | Value::Thread(_) | Value::UserData(_)) {
                return Err(fail(format!("ctx:Set({key:?}): only plain values can be saved")));
            }
            let json = Data::from_lua(value, lua)?.to_json();
            store.borrow_mut().set(&key, json).map_err(fail)
        })?;
        ctx.set("Set", set)?;

        ctx.set_readonly(true);
        Ok(ctx)
    }
}

fn data(v: &Json) -> Data {
    match v {
        Json::Null => Data::Nil,
        Json::Bool(b) => Data::Bool(*b),
        Json::Number(n) => n.as_i64().map_or_else(|| Data::Number(n.as_f64().unwrap_or_default()), Data::Integer),
        Json::String(s) => Data::String(s.clone()),
        Json::Array(items) => Data::List(items.iter().map(data).collect()),
        Json::Object(fields) => Data::Map(fields.iter().map(|(k, v)| (k.clone(), data(v))).collect()),
    }
}

/// A command id as `&'static str`, which the app's command lists use. Each distinct id is
/// leaked once; plugins add a handful.
fn intern(id: &str) -> &'static str {
    thread_local! {
        static IDS: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
    }
    IDS.with_borrow_mut(|ids| {
        if let Some(found) = ids.get(id) {
            return *found;
        }
        let leaked: &'static str = Box::leak(id.to_owned().into_boxed_str());
        ids.insert(leaked);
        leaked
    })
}
