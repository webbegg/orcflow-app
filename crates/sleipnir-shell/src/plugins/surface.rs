//! What plugins draw with: the colour names and `ui.*` settings nodes every plugin VM gets,
//! and the settings pages they add (`ctx.AddSettingsPage`), drawn by their `render(view)`, with
//! what their optional `renderActions(view)` draws at the end of the page's header (a link out,
//! a refresh button), drawn and charged as the page is. With `page` (`general`, `appearance`,
//! `notifications`) the page is a section at the end of that app page instead, with no rail tab,
//! header or actions: it titles itself with `ui.settingsList({ title })`.
//!
//! A `ui.field` or `ui.select` is keyed by its `key` (a field without one: `plugin-field-<i>`,
//! by its editor), with `actions/` before it when `renderActions` draws it, and `<plugin>/`
//! when a section does. Its root node takes the app's key, so a
//! test reaching a control by its `key` wraps it (`ui.row({}, [...])`).
//!
//! | Node | Props | What it is |
//! | --- | --- | --- |
//! | `ui.settingsList(props, rows)` | `title?` | A card of rows, ruled between them, as the app's pages draw them. |
//! | `ui.settingsRow(props, control?)` | `id`, `title`, `description?` | A row: title and description, the control at the end. |
//! | `ui.switch(props)` | `checked`, `onChange`, `disabled?` | An on/off switch; `onChange` gets `{ checked }`, the new state. |
//! | `ui.button(props)` | `label`, `onPress`, `variant?` (`"primary"`), `disabled?` | A button. |
//! | `ui.segmented(props)` | `value`, `options` (`{ id, label }`), `onChange` | Mutually exclusive buttons, keyed `<key>-<id>`; `onChange` gets `{ value }`. |
//! | `ui.field(props)` | `editor` (`ctx.CreateEditor`), `placeholder?`, `secure?`, `invalid?`, `disabled?`, `multiline?`, `rows?` (1–20), `mono?`, `clearable?`, `icon?` (an app icon's name), `w?` (points or `"full"`), `keys?`, `onChange?`, `onSubmit?`, `onKey?` | A text field over the plugin's editor. `onChange` and `onSubmit` get `{ text }`: Enter submits one line; a `multiline` field takes Enter as a new line and submits on mod+Enter. `keys` lists keys handed to `onKey` (`{ key }`) instead of the field: `ArrowUp`, `ArrowDown`, `Escape` (a second Escape in a row is the app's). The app holds a field to 2000 characters, inserting only what fits. |
//! | `ui.select(props)` | `value?`, `options` (`{ value, label }`), `placeholder?`, `label?`, `disabled?`, `onChange` | A dropdown; `onChange` gets `{ value }`. |
//!
//! Colour names: `text`, `muted`, `faint`, `accent`, `success`, `warning`, `danger`, `info`,
//! `border`, `border-muted`, `bg`, `layer1`..`layer3`, `hover`.
//!
//! A page's render is memoized on its plugin's version (which moves whenever its code runs),
//! the theme, its fields' text and caret, and which select is open; its time is charged to the
//! plugin's [`super::Budget`] like any other. Fields and selects reach only the plugin's own
//! editors and selects: the plugin being drawn is known here (`Drawing`), not taken from props.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{Color, El, Key, KeyEvent, TextEdit, Tx, col, el, row, text};
use rune_kit::{Select, SelectAppearance, Switch, TextArea, TextInput};
use rune_psychoscript::{Data, HostNode, NodeArgs, ScriptOptions};
use sleipnir_ui::palette::{Pal, kit, pal};
use sleipnir_ui::style::{CODE, HOVER_FADE, UI, UI_MED};

use super::{MAX_FIELD, Meter, OpenSelect, PluginPage};
use crate::App;
use crate::settings::widgets::{page_with, section, setting};
use crate::settings::{self, Page};

/// Labels and options kept of a segmented control, and options of a select.
const MAX_OPTIONS: usize = 12;
const MAX_LABEL: usize = 40;
const MAX_SELECT_OPTIONS: usize = 100;

/// The plugin page being drawn, for the nodes that reach the app's state for it.
struct Drawing {
    plugin: String,
    page: &'static str,
    /// A copy of its editors, as they are now.
    editors: Vec<TextEdit>,
    /// The key of its open select.
    open: Option<String>,
    /// A section: it shares its page with other plugins' sections.
    section: bool,
    /// Its actions (`renderActions`) are being drawn, not its body.
    actions: bool,
}

thread_local! {
    static DRAWING: RefCell<Option<Drawing>> = const { RefCell::new(None) };
}

/// A select's or field's `key` as the app keys it: in a section, `<plugin>/<key>`, so two
/// plugins' sections on one page, each with a select keyed alike, don't reach each other's; in
/// a page's actions, `actions/<key>`, so an editor in both the body and the actions (keyed by
/// its index when unkeyed) is two elements.
fn scoped(key: String) -> String {
    DRAWING.with_borrow(|d| match d {
        Some(d) if d.section => format!("{}/{key}", d.plugin),
        Some(d) if d.actions => format!("actions/{key}"),
        _ => key,
    })
}

/// The palette, text style and nodes every plugin VM starts with.
pub fn options(options: ScriptOptions) -> ScriptOptions {
    let options = options.palette(Rc::new(color)).text(UI, [440.0, 530.0, 600.0, 700.0]);
    [
        HostNode::new("settingsList", settings_list),
        HostNode::new("settingsRow", settings_row),
        HostNode::new("switch", switch),
        HostNode::new("button", button),
        HostNode::new("segmented", segmented),
        HostNode::new("field", field),
        HostNode::new("select", select),
    ]
    .into_iter()
    .fold(options, ScriptOptions::node)
}

fn color(name: &str, dark: bool) -> Option<Color> {
    let p = pal(dark);
    Some(match name {
        "text" => p.text,
        "muted" => p.muted,
        "faint" => p.faint,
        "accent" => p.accent,
        "success" => p.success,
        "warning" => p.warning,
        "danger" => p.danger,
        "info" => p.info,
        "border" => p.border,
        "border-muted" => p.border_muted,
        "bg" => p.bg_base,
        "layer1" => p.layer1,
        "layer2" => p.layer2,
        "layer3" => p.layer3,
        "hover" => p.hover,
        _ => return None,
    })
}

/// Settings page `id` of a running plugin, drawn, its open select's list into `layer`; `None`
/// once it's gone.
pub fn view(s: &App, p: &Pal, id: &'static str, layer: &mut Vec<El>) -> Option<El> {
    let drawn = draw(s, p, id, layer)?;
    Some(page_with(p, &format!("settings-page-{id}"), &drawn.title, &drawn.description, drawn.actions, vec![drawn.body]))
}

/// The plugins' sections of the app's page `host` (`general`...), drawn, for the end of that page.
/// A section draws its own title (`ui.settingsList({ title })`); its page's title and actions
/// aren't shown.
pub fn sections(s: &App, p: &Pal, host: &str, layer: &mut Vec<El>) -> Vec<El> {
    let ids = s.plugins.sections(host);
    ids.into_iter()
        .filter_map(|id| {
            let key = format!("plugin-section-{id}");
            // Lit while a settings search result reveals it.
            let mark = crate::settings::search::reveal_mark_around(p, &key, 12.0, 12.0);
            Some(col().key(key).w_full().children(mark).child(draw(s, p, id, layer)?.body))
        })
        .collect()
}

/// A plugin settings page or section, drawn.
struct Drawn {
    title: String,
    description: String,
    body: El,
    actions: Option<El>,
}

/// Settings page or section `id` of a running plugin, drawn, its open select's list into `layer`.
fn draw(s: &App, p: &Pal, id: &'static str, layer: &mut Vec<El>) -> Option<Drawn> {
    let plugin = s.plugins.list.iter().find(|pl| pl.contribs.borrow().pages_of(pl.vm()).any(|pg| pg.id == id))?;
    let script = plugin.script.as_ref()?;
    let (title, description, render, actions, section) = {
        let contribs = plugin.contribs.borrow();
        let PluginPage { title, description, render, actions, host, .. } = contribs.pages_of(plugin.vm()).find(|pg| pg.id == id)?;
        // A section has no header for its actions.
        (title.clone(), description.clone(), render.clone(), actions.clone().filter(|_| host.is_none()), host.is_some())
    };
    let open = s.plugins.open_select().filter(|o| o.page == id);
    // Its fields' state, by count of edits rather than by text, which may be secret.
    let mut state = std::collections::hash_map::DefaultHasher::new();
    plugin.edits().hash(&mut state);
    for e in plugin.editors() {
        (e.text.len(), e.anchor, e.focus, e.focused).hash(&mut state);
    }
    open.map(|o| &o.key).hash(&mut state);
    // A reload's VM counts its version afresh: without its id, the page drawn by the old VM, its
    // handlers that VM's functions, could be kept and every press go nowhere.
    plugin.vm().hash(&mut state);
    let version = script.version() ^ (p.theme as u64).rotate_left(40) ^ p.generation.rotate_left(52) ^ state.finish();
    let version = version ^ u64::from(p.dark).rotate_left(36);
    let drawing = Drawing {
        plugin: plugin.id().to_owned(),
        page: id,
        editors: plugin.editors().to_vec(),
        open: open.map(|o| o.key.clone()),
        section,
        actions: false,
    };
    DRAWING.with_borrow_mut(|d| *d = Some(drawing));
    // Each in a memo of the app's own: a render that throws moves the script's salt, which
    // misses every memo of the script's, so actions throwing on every build would draw the body
    // on every frame too. This one moves only with `version` (and the window's environment), and
    // has the id the script keys its root with, so the root keeps its key.
    let render_once = |part: &str, f: &rune_psychoscript::JsFn| {
        let surface = format!("settings-{part}:{id}");
        rune::memo::memo_with_hash(format!("{}{surface}", script.memo_prefix()), version, || {
            // A render that returns nothing draws nothing; one that throws draws Rune's error card.
            Meter::timed(&plugin.meter, || match script.render_fn::<App>(&surface, version, p.dark, f, &[]) {
                Ok(body) => body.unwrap_or_else(el),
                Err(err) => script.error_card::<App>(&err, p.dark),
            })
        })
    };
    let body = render_once("page", &render);
    DRAWING.with_borrow_mut(|d| d.iter_mut().for_each(|d| d.actions = true));
    let actions = actions.map(|f| render_once("page-actions", &f));
    DRAWING.with_borrow_mut(|d| *d = None);
    if let Some(open) = open {
        // Its list, out here: the trigger is inside the memoized render, which may not run.
        select_list(p, plugin.id(), open, layer);
    }
    Some(Drawn { title, description, body, actions })
}

/// The list of a plugin page's open select, anchored to its trigger.
fn select_list(p: &Pal, plugin: &str, open: &OpenSelect, layer: &mut Vec<El>) {
    let labels: Vec<&str> = open.options.iter().map(|(_, l)| l.as_str()).collect();
    let current = open.options.iter().position(|(v, _)| *v == open.current);
    let (plugin, choices, on_change) = (plugin.to_owned(), open.options.clone(), open.on_change.clone());
    let _trigger = Select::new(open.key.clone(), &labels)
        .label(open.label.clone())
        .current(current.map(|i| labels[i]))
        .appearance(SelectAppearance::Field)
        .width(220.0)
        .open(true)
        .on_close_tx(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            s.plugins.close_select();
        })
        .on_choose(move |s: &mut App, picked: &str, tx: &mut Tx| {
            s.plugins.close_select();
            let Some((value, _)) = choices.iter().find(|(_, l)| l == picked) else { return };
            tx.instant();
            if let Some(cb) = &on_change
                && s.plugins.get(&plugin).is_some_and(|p| p.life == super::Life::Running)
            {
                cb.run(s, tx, vec![("value", Data::String(value.clone()))]);
            }
        })
        .build(kit(p), layer);
}

/// Leaves a plugin's settings page that is no longer there (its plugin stopped) for Plugins,
/// and closes a select whose page isn't showing.
pub fn leave_missing_page(s: &mut App) -> bool {
    let st = settings::state(s);
    let showing = |id: &str| match st.page {
        _ if !st.open => false,
        Page::Plugin(page) => page == id,
        host => s.plugins.sections(host.id()).contains(&id),
    };
    if s.plugins.open_select().is_some_and(|o| !showing(o.page) || !s.plugins.has_page(o.page)) {
        s.plugins.close_select();
    }
    let Page::Plugin(id) = settings::state(s).page else { return false };
    if s.plugins.pages().iter().any(|(page, _)| *page == id) {
        return false;
    }
    settings::show_page(s, Page::Plugins);
    true
}

fn p(a: &NodeArgs) -> Pal {
    *pal(a.dark())
}

fn cut(s: &str, max: usize) -> String {
    super::ctx::cut(s.to_owned(), max)
}

fn settings_list(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let title = a.string("title").map(|t| cut(t, super::MAX_TITLE));
    // Siblings need their own keys: by default a list is keyed by its title.
    let key = a.string("key").map(str::to_owned).unwrap_or_else(|| match &title {
        Some(t) => format!("plugin-list-{t}"),
        None => "plugin-list".to_owned(),
    });
    let rows = std::mem::take(&mut a.children);
    Ok(section(&p, &key, title.as_deref(), rows))
}

fn settings_row(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let id = a.string("id").unwrap_or_default().to_owned();
    let title = cut(a.string("title").unwrap_or_default(), super::MAX_TITLE);
    let description = cut(a.string("description").unwrap_or_default(), super::MAX_PAGE_DESC);
    let control = if a.children.is_empty() { el() } else { a.children.remove(0) };
    Ok(setting(&p, &id, &title, &description, control))
}

/// Greys out a control that takes no input.
fn disabled(el: El) -> El {
    el.disabled(true).layer_opacity(0.5)
}

fn switch(a: &mut NodeArgs) -> Result<El, String> {
    let checked = a.flag("checked");
    let s = Switch::new(checked).web().build(kit(&p(a))).labelled_by("title").described_by("about");
    if a.flag("disabled") {
        return Ok(disabled(s));
    }
    Ok(a.on_press_with(s, "onChange", vec![("checked", Data::Bool(!checked))]))
}

fn button(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let label = cut(a.string("label").unwrap_or_default(), MAX_LABEL);
    let primary = a.string("variant") == Some("primary");
    let mut b = row().role("button").label(label.clone()).focusable(true).h(28.0).px(10.0).radius(6.0).center_y();
    b = if primary {
        b.fill(p.q.submit).border(1.0, p.q.submit_ring).child(text(label).font(UI_MED).color(p.q.submit_text))
    } else {
        b.border(1.0, p.border_muted).hover(p.hover).hover_motion(HOVER_FADE, HOVER_FADE).child(text(label).font(UI).color(p.text))
    };
    if a.flag("disabled") {
        return Ok(disabled(b));
    }
    Ok(a.on_press(b, "onPress"))
}

/// The keys a field can hand to its plugin (`keys`), by the name `onKey` gets: `(key, shift)`.
const HANDED_KEYS: &[(&str, Key, bool)] = &[
    ("ArrowUp", Key::Up, false),
    ("ArrowDown", Key::Down, false),
    // A second Escape in a row is the app's, so no field keeps the keyboard; Tab is never handed.
    ("Escape", Key::Escape, false),
];

/// How many characters of the selection's replacement fit in `edit` under [`MAX_FIELD`].
fn room(edit: &TextEdit) -> usize {
    let (a, b) = edit.range();
    let selected = edit.text.get(a.min(b)..a.max(b)).map_or(0, |s| s.chars().count());
    MAX_FIELD.saturating_sub(edit.text.chars().count() - selected)
}

/// Puts what fits of `text` in place of editor `i`'s selection, if not all of it does; returns
/// whether it did (the field's own edit then mustn't run). Like a field's own length limit,
/// which a kit field has no setter for.
fn insert_what_fits(s: &mut App, plugin: &str, i: usize, text: &str) -> bool {
    let edit = s.plugins.editor_mut(plugin, i);
    let room = room(edit);
    if text.chars().count() <= room {
        return false;
    }
    let fits: String = text.chars().take(room).collect();
    if !fits.is_empty() {
        edit.insert(&fits);
    }
    true
}

/// `ui.field`: a text field over editor `editor.id` of the plugin being drawn; one line, or
/// several with `multiline` (Enter makes a new line, mod+Enter submits).
fn field(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let i = a.data("editor").and_then(|e| e.get("id").as_i64()).ok_or("ui.field needs an editor from ctx.CreateEditor")?;
    let i = usize::try_from(i).map_err(|_| format!("ui.field: no editor {i}"))?;
    let keys: Vec<(&'static str, Key, bool)> = match a.data("keys") {
        None => Vec::new(),
        Some(Data::List(names)) => names
            .iter()
            .map(|n| {
                let name = n.as_str().unwrap_or_default();
                HANDED_KEYS.iter().find(|(k, _, _)| *k == name).cloned().ok_or_else(|| {
                    let known: Vec<&str> = HANDED_KEYS.iter().map(|(k, _, _)| *k).collect();
                    format!("ui.field can't hand the key {:?} to a plugin (it can: {})", cut(name, MAX_LABEL), known.join(", "))
                })
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err("ui.field keys must be a list of key names".into()),
    };
    let icon = match a.string("icon") {
        None => None,
        Some(name) => Some(
            rune_theme_opencode::icons::ALL
                .iter()
                .copied()
                .find(|i| i.name == name)
                .ok_or_else(|| format!("ui.field has no icon {:?}", cut(name, MAX_LABEL)))?,
        ),
    };
    let width = match (a.number("w"), a.string("w")) {
        (_, Some("full")) => None,
        (Some(w), _) if w > 0.0 => Some((w as f32).min(640.0)),
        _ => Some(220.0),
    };
    DRAWING.with_borrow(|d| {
        let d = d.as_ref().ok_or("ui.field draws only on a settings page")?;
        let edit = d.editors.get(i).ok_or_else(|| format!("ui.field: no editor {i} (make one with ctx.CreateEditor)"))?;
        let key = scoped(a.string("key").map_or_else(|| format!("plugin-field-{i}"), str::to_owned));
        let placeholder = cut(a.string("placeholder").unwrap_or_default(), MAX_LABEL);
        let off = a.flag("disabled");
        let on_edit = editor_of(d.plugin.clone(), i);
        let (plugin, on_change) = (d.plugin.clone(), a.press_later("onChange"));
        let changed = move |s: &mut App, tx: &mut Tx| {
            let Some(text) = s.plugins.editor_changed(&plugin, i) else { return };
            if let Some(cb) = &on_change {
                cb.run(s, tx, vec![("text", Data::String(text))]);
            }
        };
        let submit = a.press_later("onSubmit").map(|cb| {
            let plugin = d.plugin.clone();
            Rc::new(move |s: &mut App, tx: &mut Tx| {
                let text = s.plugins.editor_mut(&plugin, i).text.clone();
                cb.run(s, tx, vec![("text", Data::String(text))]);
            })
        });
        let on_key = a.press_later("onKey").filter(|_| !keys.is_empty());
        let (plugin, report) = (d.plugin.clone(), changed.clone());
        // Keys the plugin asked for go to it; text that would go past the limit is cut.
        let hand_key = move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
            let plain = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo);
            let escaped = std::mem::take(&mut s.plugins.escaped);
            if let Key::Text(t) = &ev.key
                && plain
                && insert_what_fits(s, &plugin, i, t)
            {
                report(s, tx);
                return true;
            }
            let Some(cb) = &on_key else { return false };
            let Some((name, key, _)) = keys.iter().find(|(_, k, shift)| plain && ev.key == *k && ev.mods.shift == *shift) else {
                return false;
            };
            if *key == Key::Escape {
                if escaped.as_ref().is_some_and(|(p, j)| *p == plugin && *j == i) {
                    return false;
                }
                s.plugins.escaped = Some((plugin.clone(), i));
            }
            tx.instant();
            if tx.key_repeat() {
                return true;
            }
            cb.run(s, tx, vec![("key", Data::String((*name).to_owned()))]);
            true
        };
        let (plugin, report) = (d.plugin.clone(), changed.clone());
        let paste = move |s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx| {
            let took = insert_what_fits(s, &plugin, i, content.text());
            if took {
                report(s, tx);
            }
            took
        };
        let built = if a.flag("multiline") {
            let rows = a.number("rows").map_or(3, |r| r.clamp(1.0, 20.0) as usize);
            let mut area = TextArea::new(edit)
                .label(placeholder.clone())
                .placeholder(placeholder)
                .rows(rows)
                .width(width)
                .invalid(a.flag("invalid"))
                .disabled(off);
            if a.flag("secure") {
                area = area.secure();
            }
            if !off {
                // Enter makes a new line and mod+Enter submits (the editor's own Return would
                // submit a paragraph).
                let (plugin, report) = (d.plugin.clone(), changed.clone());
                area = area.on_edit(on_edit).on_change(changed).on_input_paste(paste).on_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
                    if ev.key == Key::Enter && !ev.mods.alt && !ev.mods.shift {
                        if ev.mods.cmd || ev.mods.ctrl || ev.mods.logo {
                            // Once a press, as a field's own submit.
                            if let Some(submit) = submit.as_ref().filter(|_| !tx.key_repeat()) {
                                submit(s, tx);
                            }
                        } else if room(s.plugins.editor_mut(&plugin, i)) > 0 {
                            s.plugins.editor_mut(&plugin, i).insert("\n");
                            report(s, tx);
                        }
                        return true;
                    }
                    hand_key(s, ev, tx)
                });
            }
            area.build(kit(&p))
        } else {
            let mut input =
                TextInput::new(edit).label(placeholder.clone()).placeholder(placeholder).width(width).invalid(a.flag("invalid")).disabled(off);
            if a.flag("mono") {
                input = input.text_style(CODE);
            }
            if a.flag("secure") {
                input = input.secure();
            }
            if let Some(icon) = icon {
                input = input.leading_icon(icon);
            }
            if !off {
                input = input.on_edit(on_edit);
                if a.flag("clearable") {
                    let plugin = d.plugin.clone();
                    let report = changed.clone();
                    input = input.clear_button().on_action(move |s: &mut App, tx: &mut Tx| {
                        tx.instant();
                        s.plugins.editor_mut(&plugin, i).replace_text("");
                        report(s, tx);
                    });
                }
                input = input.on_change(changed).on_input_paste(paste).on_key(hand_key);
                if let Some(submit) = submit {
                    input = input.on_submit(move |s: &mut App, tx: &mut Tx| submit(s, tx));
                }
            }
            input.build(kit(&p))
        };
        Ok(built.key(key))
    })
}

/// What a field of plugin `plugin` edits: its editor `i`.
fn editor_of(plugin: String, i: usize) -> impl for<'a> Fn(&'a mut App) -> &'a mut TextEdit + 'static {
    move |s: &mut App| s.plugins.editor_mut(&plugin, i)
}

/// `ui.select`: the trigger; its list is drawn by [`view`] while it's open.
fn select(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let key = scoped(a.string("key").unwrap_or("plugin-select").to_owned());
    let current = a.string("value").unwrap_or_default().to_owned();
    let placeholder = cut(a.string("placeholder").unwrap_or_default(), MAX_LABEL);
    let label = cut(a.string("label").unwrap_or(&placeholder), MAX_LABEL);
    let options: Vec<(String, String)> = match a.data("options") {
        Some(Data::List(items)) => {
            // The list reports a pick by its label: an option whose label (as cut) is taken is
            // left out, so a pick can't name the wrong value.
            let mut seen = std::collections::HashSet::new();
            items
                .iter()
                .take(MAX_SELECT_OPTIONS)
                .filter_map(|o| {
                    let value = o.get("value").as_str()?.to_owned();
                    let label = o.get("label").as_str().map_or_else(|| value.clone(), str::to_owned);
                    Some((cut(&value, MAX_LABEL), cut(&label, MAX_LABEL)))
                })
                .filter(|(_, label)| seen.insert(label.clone()))
                .collect()
        }
        _ => return Err("options must be a list of { value, label }".into()),
    };
    DRAWING.with_borrow(|d| {
        let d = d.as_ref().ok_or("ui.select draws only on a settings page")?;
        let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
        let shown = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.as_str());
        let mut select = Select::new(key.clone(), &labels)
            .label(label.clone())
            .current(shown)
            .placeholder(placeholder.clone())
            .appearance(SelectAppearance::Field)
            .width(220.0)
            .open(d.open.as_deref() == Some(key.as_str()));
        if a.flag("disabled") {
            return Ok(disabled(select.trigger(kit(&p))));
        }
        let (plugin, page) = (d.plugin.clone(), d.page);
        let open = OpenSelect { page, key, label, options: options.clone(), current, on_change: a.press_later("onChange") };
        select = select.on_toggle(move |s: &mut App| s.plugins.toggle_select(&plugin, open.clone()));
        Ok(select.trigger(kit(&p)))
    })
}

fn segmented(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let key = a.string("key").unwrap_or("segmented").to_owned();
    let current = a.string("value").unwrap_or_default().to_owned();
    let options: Vec<(String, String)> = match a.data("options") {
        Some(Data::List(items)) => items
            .iter()
            .take(MAX_OPTIONS)
            .filter_map(|o| {
                let id = o.get("id").as_str()?.to_owned();
                let label = o.get("label").as_str().map_or_else(|| id.clone(), str::to_owned);
                Some((cut(&id, MAX_LABEL), cut(&label, MAX_LABEL)))
            })
            .collect(),
        _ => return Err("options must be a list of { id, label }".into()),
    };
    let press = a.press_later("onChange");
    let mut group = row().key(key.clone()).role("radiogroup").focus_group().gap(2.0).padding(2.0).radius(8.0).fill(p.layer2);
    for (id, label) in options {
        let on = id == current;
        let mut option = el()
            .key(format!("{key}-{id}"))
            .role("radio")
            .checked(on)
            .focusable(true)
            .focus_selected(on)
            .h(26.0)
            .px(10.0)
            .radius(6.0)
            .center_y()
            .fill(if on { p.bg_base } else { Color::TRANSPARENT })
            .hover(if on { p.bg_base } else { p.hover })
            .hover_motion(HOVER_FADE, HOVER_FADE)
            .child(text(label).font(UI).color(if on { p.text } else { p.muted }));
        if let Some(press) = &press {
            option = press.attach(option, vec![("value", Data::String(id))]);
        }
        group = group.child(option);
    }
    Ok(col().child(group))
}
