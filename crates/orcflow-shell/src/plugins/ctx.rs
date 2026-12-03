//! `ctx`, the object a plugin's `activate` receives: everything a plugin can reach.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use crate::keymap::Shortcut;
use crate::shell::toast::{Kind, Notice};
use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{Data, Host, JsError, JsFn, JsResult};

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
    /// `ctx.ListWindows`, for a plugin whose manifest asks for it; otherwise `ctx` has none.
    pub windows: Option<super::windows::Lister>,
}

fn fail(msg: String) -> JsError {
    JsError::runtime(msg)
}

/// The first `max` characters of `s`, with an ellipsis if any were cut.
pub(super) fn cut(mut s: String, max: usize) -> String {
    if let Some((at, _)) = s.char_indices().nth(max) {
        s.truncate(at);
        s.push('\u{2026}');
    }
    s
}

/// `obj[name] = f`, a host function whose error is thrown in the script.
fn method(ctx: &mut HostCtx<'_>, obj: Val, name: &str, f: impl Fn(&mut HostCtx<'_>, DirectArgs<'_>) -> JsResult<Val> + 'static) {
    let func = ctx.new_local_fn(name, move |ctx, args| f(ctx, args).map_err(|e| e.to_val(ctx)));
    ctx.obj_set_str(obj, name, func);
}

fn field(ctx: &HostCtx<'_>, obj: Val, key: &str) -> Val {
    ctx.obj_get_str(obj, key).unwrap_or(Val::UNDEFINED)
}

fn string(ctx: &HostCtx<'_>, v: Val, what: &str) -> JsResult<String> {
    ctx.as_str(v).ok_or_else(|| JsError::type_error(format!("{what} must be a string, not {}", ctx.type_name(v))))
}

fn opt_string(ctx: &HostCtx<'_>, v: Val, what: &str) -> JsResult<Option<String>> {
    if v.is_nullish() { Ok(None) } else { string(ctx, v, what).map(Some) }
}

fn object(ctx: &HostCtx<'_>, v: Val, what: &str) -> JsResult<Val> {
    if ctx.is_object(v) && !ctx.is_fn(v) {
        Ok(v)
    } else {
        Err(JsError::type_error(format!("{what} must be an object, not {}", ctx.type_name(v))))
    }
}

/// `Object.freeze`, as the VM started: taken before any plugin code runs, so a plugin can't
/// swap it for something that leaves `ctx` writable.
#[derive(Clone)]
struct Freeze(JsFn);

/// [`super::ScriptOptions::setup`]: keeps `Object.freeze` for [`freeze`].
pub(super) fn setup(host: &mut Host<'_>) -> JsResult<()> {
    let ctx = host.ctx();
    let object = ctx.get_global("Object").ok_or_else(|| fail("no Object".into()))?;
    let freeze = ctx.obj_get_str(object, "freeze").ok_or_else(|| fail("no Object.freeze".into()))?;
    let freeze = JsFn::pin(ctx, freeze).ok_or_else(|| fail("Object.freeze is not a function".into()))?;
    ctx.set_user_data(Freeze(freeze));
    Ok(())
}

/// Makes `obj` read-only to the script.
fn freeze(ctx: &mut HostCtx<'_>, obj: Val) -> JsResult<()> {
    let f = ctx.get_user_data::<Freeze>().ok_or_else(|| fail("Object.freeze was not kept".into()))?;
    let f = f.0.val(ctx);
    ctx.call_fn_val(f, Val::UNDEFINED, &[obj]).map(|_| ()).map_err(|e| fail(ctx.format_val(e)))
}

impl Bindings {
    /// Calls the entry module's `activate(ctx)`, if it has one, for the VM `vm` starting.
    pub fn activate(&self, ctx: &mut HostCtx<'_>, module: Val, vm: u64) -> JsResult<()> {
        let activate = field(ctx, module, "activate");
        if activate.is_nullish() {
            return Ok(());
        }
        if !ctx.is_fn(activate) {
            return Err(JsError::type_error(format!("activate must be a function, not {}", ctx.type_name(activate))));
        }
        let plugin_ctx = self.ctx(ctx, vm)?;
        let out = ctx.call_fn_val(activate, module, &[plugin_ctx]).map_err(|e| fail(ctx.format_val(e)))?;
        // What it awaits would run after the plugin counts as started, failing nowhere.
        if ctx.is_object(out) && ctx.obj_get_str(out, "then").is_some_and(|t| ctx.is_fn(t)) {
            return Err(fail("activate must not be async: it must add what the plugin has before it returns".into()));
        }
        Ok(())
    }

    /// `ctx` for VM `vm`: what it adds is tagged with it, and counted against it alone.
    fn ctx(&self, ctx: &mut HostCtx<'_>, vm: u64) -> JsResult<Val> {
        let obj = ctx.new_object(7);

        let (plugin, contribs) = (self.plugin.clone(), self.contribs.clone());
        method(ctx, obj, "AddCommand", move |ctx, args| {
            // Every read of the spec (which may run script code) comes before the borrow.
            let spec = object(ctx, args.get(0), "AddCommand's spec")?;
            let id = string(ctx, field(ctx, spec, "id"), "id")?;
            let prefix = format!("{plugin}.");
            if !id.starts_with(&prefix) || id.len() == prefix.len() {
                return Err(fail(format!("command id {id:?} must start with \"{prefix}\"")));
            }
            if id.len() - prefix.len() > MAX_NAME {
                return Err(fail(format!("command id is too long (over {MAX_NAME} characters after \"{prefix}\")")));
            }
            let title = string(ctx, field(ctx, spec, "title"), "title")?;
            if title.chars().count() > MAX_TITLE {
                return Err(fail(format!("command title is too long (over {MAX_TITLE} characters)")));
            }
            let run = field(ctx, spec, "run");
            let run = JsFn::pin(ctx, run).ok_or_else(|| JsError::type_error("run must be a function"))?;
            let keybind = match opt_string(ctx, field(ctx, spec, "keybind"), "keybind")? {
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
            Ok(Val::UNDEFINED)
        });

        let (plugin, contribs) = (self.plugin.clone(), self.contribs.clone());
        method(ctx, obj, "AddSettingsPage", move |ctx, args| {
            let spec = object(ctx, args.get(0), "AddSettingsPage's spec")?;
            let id = string(ctx, field(ctx, spec, "id"), "id")?;
            if !valid_word(&id) {
                return Err(fail(format!("settings page id {id:?} must be 1 to {MAX_NAME} lowercase letters, digits or dashes")));
            }
            let title = string(ctx, field(ctx, spec, "title"), "title")?;
            if title.chars().count() > MAX_NAME {
                return Err(fail(format!("settings page title is too long (over {MAX_NAME} characters)")));
            }
            let description = opt_string(ctx, field(ctx, spec, "description"), "description")?.unwrap_or_default();
            if description.chars().count() > MAX_PAGE_DESC {
                return Err(fail(format!("settings page description is too long (over {MAX_PAGE_DESC} characters)")));
            }
            let host = match opt_string(ctx, field(ctx, spec, "page"), "page")? {
                None => None,
                Some(page) => Some(*HOST_PAGES.iter().find(|h| **h == page).ok_or_else(|| {
                    fail(format!("settings page {id:?} can't go on page {page:?}: it can be general, appearance or notifications"))
                })?),
            };
            let render = field(ctx, spec, "render");
            let render = JsFn::pin(ctx, render).ok_or_else(|| JsError::type_error("render must be a function"))?;
            let actions = field(ctx, spec, "renderActions");
            let actions = match actions.is_nullish() {
                true => None,
                false => Some(JsFn::pin(ctx, actions).ok_or_else(|| JsError::type_error("renderActions must be a function"))?),
            };
            let id = intern(&format!("{plugin}.{id}"))?;
            let mut c = contribs.borrow_mut();
            if c.pages_of(Some(vm)).any(|p| p.id == id) {
                return Err(fail(format!("settings page {id:?} was already added")));
            }
            if c.pages_of(Some(vm)).count() >= MAX_PAGES {
                return Err(fail(format!("too many settings pages (a plugin can add {MAX_PAGES})")));
            }
            c.pages.push(PluginPage { vm, id, title, description, host, render, actions });
            Ok(Val::UNDEFINED)
        });

        let (plugin, requests) = (self.plugin.clone(), self.requests.clone());
        method(ctx, obj, "Toast", move |ctx, args| {
            if requests.borrow().len() >= MAX_QUEUED {
                return Err(fail(format!("too many toasts at once (over {MAX_QUEUED})")));
            }
            let title = string(ctx, args.get(0), "the toast's title")?;
            let body = opt_string(ctx, args.get(1), "the toast's body")?;
            let mut notice = Notice::new(cut(title, MAX_TOAST_TITLE)).body(cut(body.unwrap_or_default(), MAX_TOAST_BODY));
            let opts = args.get(2);
            if !opts.is_nullish() {
                let opts = object(ctx, opts, "the toast's options")?;
                if let Some(kind) = opt_string(ctx, field(ctx, opts, "kind"), "kind")? {
                    let kind = Kind::parse(&kind).ok_or_else(|| fail(format!("toast kind {kind:?} is not info, success, warning, or error")))?;
                    notice = notice.kind(kind);
                }
                let action = field(ctx, opts, "action");
                if !action.is_nullish() {
                    let action = object(ctx, action, "action")?;
                    let label = string(ctx, field(ctx, action, "label"), "action.label")?;
                    let command = string(ctx, field(ctx, action, "command"), "action.command")?;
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
            let mut queue = requests.borrow_mut();
            // Reading the options may have run script code that queued toasts of its own.
            if queue.len() >= MAX_QUEUED {
                return Err(fail(format!("too many toasts at once (over {MAX_QUEUED})")));
            }
            queue.push(Request::Toast(notice));
            Ok(Val::UNDEFINED)
        });

        let store = self.store.clone();
        method(ctx, obj, "Get", move |ctx, args| {
            let key = string(ctx, args.get(0), "key")?;
            let value = store.borrow().get(&key).map_or(Data::Nil, |v| Data::from_json(&v));
            Ok(value.to_val(ctx))
        });

        let store = self.store.clone();
        method(ctx, obj, "Set", move |ctx, args| {
            let key = string(ctx, args.get(0), "key")?;
            let value = args.get(1);
            if ctx.is_fn(value) || !matches!(ctx.type_name(value), "undefined" | "null" | "boolean" | "number" | "string" | "object") {
                return Err(fail(format!("ctx.Set({key:?}): only plain values can be saved")));
            }
            let json = Data::from_val(ctx, value).to_json();
            store.borrow_mut().set(&key, json).map_err(fail)?;
            Ok(Val::UNDEFINED)
        });

        let create_editor = self.create_editor(ctx);
        ctx.obj_set_str(obj, "CreateEditor", create_editor);

        if let Some(lister) = self.windows {
            method(ctx, obj, "ListWindows", move |ctx, _| {
                let snapshot = (lister.0)().map_err(fail)?;
                Ok(Data::from_json(&snapshot.to_json()).to_val(ctx))
            });
        }

        freeze(ctx, obj)?;
        Ok(obj)
    }

    /// `ctx.CreateEditor(initial?)`: editor `{ id: n }`, the n-th this start made, with
    /// `GetText` and `SetText` methods. A start that finds editor n already there (the error
    /// card's Reload) gets it as the user left it.
    fn create_editor(&self, ctx: &mut HostCtx<'_>) -> Val {
        let (texts, made) = (self.texts.clone(), Cell::new(0usize));
        let make = move |ctx: &mut HostCtx<'_>, args: DirectArgs<'_>| -> JsResult<Val> {
            let initial = opt_string(ctx, args.get(0), "the editor's text")?;
            let i = made.get();
            if i >= MAX_EDITORS {
                return Err(fail(format!("too many editors (a plugin can make {MAX_EDITORS})")));
            }
            made.set(i + 1);
            {
                let mut t = texts.borrow_mut();
                if i >= t.texts.len() {
                    t.texts.push(clip(initial.unwrap_or_default()));
                }
            }
            let editor = ctx.new_object(3);
            ctx.obj_set_str(editor, "id", Val::from(i));
            let t = texts.clone();
            method(ctx, editor, "GetText", move |ctx, _| {
                let text = t.borrow().texts.get(i).cloned().unwrap_or_default();
                Ok(ctx.new_str(&text))
            });
            let t = texts.clone();
            method(ctx, editor, "SetText", move |ctx, args| {
                let text = string(ctx, args.get(0), "text")?;
                let mut t = t.borrow_mut();
                let Some(slot) = t.texts.get_mut(i) else { return Err(fail(format!("no editor {i}"))) };
                *slot = clip(text);
                if !t.set.contains(&i) {
                    t.set.push(i);
                }
                Ok(Val::UNDEFINED)
            });
            freeze(ctx, editor)?;
            Ok(editor)
        };
        ctx.new_local_fn("CreateEditor", move |ctx, args| make(ctx, args).map_err(|e| e.to_val(ctx)))
    }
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

/// Distinct command and page ids kept for the whole run, across every plugin and reload.
pub(super) const MAX_IDS: usize = 4096;

/// The app's pages a plugin's settings page can be a section of (`page`), by id.
const HOST_PAGES: [&str; 3] = ["general", "appearance", "notifications"];

/// A command or page id as `&'static str`, which the app's lists use. Each distinct id is
/// leaked once; plugins add a handful, and a plugin making new ones on every reload runs out at
/// [`MAX_IDS`] rather than growing the app without end.
fn intern(id: &str) -> JsResult<&'static str> {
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
