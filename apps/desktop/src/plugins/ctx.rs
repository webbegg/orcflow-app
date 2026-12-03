//! `ctx`, the table a plugin's `activate` receives: everything a plugin can reach.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::keymap::Shortcut;
use crate::shell::toast::{Kind, Notice};
use rune_luau::Data;
use rune_luau::mlua::{self, FromLua, Function, Lua, Table, Value};
use serde_json::Value as Json;

use super::{
    Contribs, MAX_ACTION_LABEL, MAX_COMMANDS, MAX_EDITORS, MAX_FIELD, MAX_NAME, MAX_PAGE_DESC, MAX_PAGES, MAX_QUEUED, MAX_TITLE,
    MAX_TOAST_BODY, MAX_TOAST_TITLE, PluginCommand, PluginPage, PluginStore, Request, Texts,
};

/// What one plugin's bindings reach.
pub(super) struct Bindings {
    pub plugin: String,
    pub contribs: Rc<RefCell<Contribs>>,
    pub store: Rc<RefCell<PluginStore>>,
    pub requests: Rc<RefCell<Vec<Request>>>,
    pub texts: Rc<RefCell<Texts>>,
}

fn fail(msg: String) -> mlua::Error {
    mlua::Error::runtime(msg)
}

/// The first `max` characters of `s`, with an ellipsis if any were cut.
pub(super) fn cut(mut s: String, max: usize) -> String {
    if let Some((at, _)) = s.char_indices().nth(max) {
        s.truncate(at);
        s.push('\u{2026}');
    }
    s
}

impl Bindings {
    /// Calls the entry module's `activate(ctx)`, if it has one, for the VM `vm` starting.
    pub fn activate(&self, lua: &Lua, module: &Table, vm: u64) -> mlua::Result<()> {
        let Some(activate) = module.get::<Option<Function>>("activate")? else { return Ok(()) };
        activate.call::<()>(self.ctx(lua, vm)?)
    }

    /// `ctx` for VM `vm`: what it adds is tagged with it, and counted against it alone.
    fn ctx(&self, lua: &Lua, vm: u64) -> mlua::Result<Table> {
        let ctx = lua.create_table()?;

        let (plugin, contribs) = (self.plugin.clone(), self.contribs.clone());
        let add_command = lua.create_function(move |_, (_this, spec): (Value, Table)| {
            let id: String = spec.get("id")?;
            let prefix = format!("{plugin}.");
            if !id.starts_with(&prefix) || id.len() == prefix.len() {
                return Err(fail(format!("command id {id:?} must start with \"{prefix}\"")));
            }
            if id.len() - prefix.len() > MAX_NAME {
                return Err(fail(format!("command id is too long (over {MAX_NAME} characters after \"{prefix}\")")));
            }
            let title: String = spec.get("title")?;
            if title.chars().count() > MAX_TITLE {
                return Err(fail(format!("command title is too long (over {MAX_TITLE} characters)")));
            }
            let run: Function = spec.get("run")?;
            let keybind = match spec.get::<Option<String>>("keybind")? {
                None => None,
                Some(k) => {
                    // Whether it reads doesn't depend on the leader key.
                    let any = rune::Chord::parse("ctrl+a").map_err(|e| fail(e.to_string()))?;
                    Shortcut::read(&k, any).map_err(|e| fail(format!("keybind {k:?}: {e}")))?;
                    if k.split(',').any(|alt| alt.trim().eq_ignore_ascii_case(crate::keymap::LEADER)) {
                        return Err(fail(format!("keybind {k:?}: the leader alone starts the app's shortcuts")));
                    }
                    Some(k)
                }
            };
            let mut c = contribs.borrow_mut();
            if c.commands_of(Some(vm)).any(|x| x.id == id) {
                return Err(fail(format!("command {id:?} was already added")));
            }
            if c.commands_of(Some(vm)).count() >= MAX_COMMANDS {
                return Err(fail(format!("too many commands (a plugin can add {MAX_COMMANDS})")));
            }
            c.commands.push(PluginCommand { vm, id: intern(&id)?, title, keybind, run });
            Ok(())
        })?;
        ctx.set("AddCommand", add_command)?;

        let (plugin, contribs) = (self.plugin.clone(), self.contribs.clone());
        let add_page = lua.create_function(move |_, (_this, spec): (Value, Table)| {
            let id: String = spec.get("id")?;
            if !valid_word(&id) {
                return Err(fail(format!(
                    "settings page id {id:?} must be 1 to {MAX_NAME} lowercase letters, digits or dashes"
                )));
            }
            let title: String = spec.get("title")?;
            if title.chars().count() > MAX_NAME {
                return Err(fail(format!("settings page title is too long (over {MAX_NAME} characters)")));
            }
            let description = spec.get::<Option<String>>("description")?.unwrap_or_default();
            if description.chars().count() > MAX_PAGE_DESC {
                return Err(fail(format!("settings page description is too long (over {MAX_PAGE_DESC} characters)")));
            }
            let render: Function = spec.get("render")?;
            let id = intern(&format!("{plugin}.{id}"))?;
            let mut c = contribs.borrow_mut();
            if c.pages_of(Some(vm)).any(|p| p.id == id) {
                return Err(fail(format!("settings page {id:?} was already added")));
            }
            if c.pages_of(Some(vm)).count() >= MAX_PAGES {
                return Err(fail(format!("too many settings pages (a plugin can add {MAX_PAGES})")));
            }
            c.pages.push(PluginPage { vm, id, title, description, render });
            Ok(())
        })?;
        ctx.set("AddSettingsPage", add_page)?;

        let (plugin, requests) = (self.plugin.clone(), self.requests.clone());
        let toast = lua.create_function(move |_, (_this, title, body, opts): (Value, String, Option<String>, Option<Table>)| {
            let mut queue = requests.borrow_mut();
            if queue.len() >= MAX_QUEUED {
                return Err(fail(format!("too many toasts at once (over {MAX_QUEUED})")));
            }
            let mut notice = Notice::new(cut(title, MAX_TOAST_TITLE)).body(cut(body.unwrap_or_default(), MAX_TOAST_BODY));
            if let Some(opts) = opts {
                if let Some(kind) = opts.get::<Option<String>>("kind")? {
                    let kind = Kind::parse(&kind)
                        .ok_or_else(|| fail(format!("toast kind {kind:?} is not info, success, warning, or error")))?;
                    notice = notice.kind(kind);
                }
                if let Some(action) = opts.get::<Option<Table>>("action")? {
                    let (label, command): (String, String) = (action.get("label")?, action.get("command")?);
                    // A toast's button runs the plugin's own commands only: the id names one of
                    // them, and `plugin_action` keeps it off the app's (a plugin may be called
                    // `sidebar`).
                    let prefix = format!("{plugin}.");
                    if !command.starts_with(&prefix) || command.len() == prefix.len() {
                        return Err(fail(format!("toast action command {command:?} must start with \"{prefix}\" and name a command")));
                    }
                    if label.trim().is_empty() {
                        return Err(fail("toast action label is empty".to_owned()));
                    }
                    notice = notice.plugin_action(cut(label, MAX_ACTION_LABEL), command);
                }
            }
            queue.push(Request::Toast(notice));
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

        ctx.set("CreateEditor", self.create_editor(lua)?)?;

        ctx.set_readonly(true);
        Ok(ctx)
    }
}

impl Bindings {
    /// `ctx:CreateEditor(initial?)`: editor `{ id = n }`, the n-th this start made, with
    /// `GetText` and `SetText` methods. A start that finds editor n already there (the error
    /// card's Reload) gets it as the user left it.
    fn create_editor(&self, lua: &Lua) -> mlua::Result<Function> {
        let methods = lua.create_table()?;
        let texts = self.texts.clone();
        methods.set(
            "GetText",
            lua.create_function(move |_, this: Table| {
                let i = this.raw_get::<usize>("id")?;
                Ok(texts.borrow().texts.get(i).cloned().unwrap_or_default())
            })?,
        )?;
        let texts = self.texts.clone();
        methods.set(
            "SetText",
            lua.create_function(move |_, (this, text): (Table, String)| {
                let i = this.raw_get::<usize>("id")?;
                let mut t = texts.borrow_mut();
                let Some(slot) = t.texts.get_mut(i) else { return Err(fail(format!("no editor {i}"))) };
                *slot = clip(text);
                if !t.set.contains(&i) {
                    t.set.push(i);
                }
                Ok(())
            })?,
        )?;
        let meta = lua.create_table()?;
        meta.set("__index", methods)?;
        meta.set("__metatable", false)?;
        methods_readonly(&meta)?;

        let (texts, made) = (self.texts.clone(), std::cell::Cell::new(0usize));
        lua.create_function(move |lua, (_this, initial): (Value, Option<String>)| {
            let i = made.get();
            if i >= MAX_EDITORS {
                return Err(fail(format!("too many editors (a plugin can make {MAX_EDITORS})")));
            }
            made.set(i + 1);
            let mut t = texts.borrow_mut();
            if i >= t.texts.len() {
                t.texts.push(clip(initial.unwrap_or_default()));
            }
            let editor = lua.create_table()?;
            editor.raw_set("id", i)?;
            editor.set_metatable(Some(meta.clone()))?;
            Ok(editor)
        })
    }
}

fn methods_readonly(meta: &Table) -> mlua::Result<()> {
    if let Value::Table(methods) = meta.raw_get::<Value>("__index")? {
        methods.set_readonly(true);
    }
    meta.set_readonly(true);
    Ok(())
}

/// At most [`MAX_FIELD`] characters of `s`.
fn clip(mut s: String) -> String {
    if let Some((at, _)) = s.char_indices().nth(MAX_FIELD) {
        s.truncate(at);
    }
    s
}

/// A page id: lowercase letters, digits and dashes.
fn valid_word(id: &str) -> bool {
    (1..=MAX_NAME).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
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

/// Distinct command and page ids kept for the whole run, across every plugin and reload.
pub(super) const MAX_IDS: usize = 4096;

/// A command or page id as `&'static str`, which the app's lists use. Each distinct id is
/// leaked once; plugins add a handful, and a plugin making new ones on every reload runs out at
/// [`MAX_IDS`] rather than growing the app without end.
fn intern(id: &str) -> mlua::Result<&'static str> {
    thread_local! {
        static IDS: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
    }
    IDS.with_borrow_mut(|ids| {
        if let Some(found) = ids.get(id) {
            return Ok(*found);
        }
        if ids.len() >= MAX_IDS {
            return Err(fail(format!("too many distinct command and page ids this run (over {MAX_IDS})")));
        }
        let leaked: &'static str = Box::leak(id.to_owned().into_boxed_str());
        ids.insert(leaked);
        Ok(leaked)
    })
}
