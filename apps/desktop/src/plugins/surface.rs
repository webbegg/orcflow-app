//! What plugins draw with: the colour names and `ui.*` settings nodes every plugin VM gets,
//! and the settings pages they add (`ctx:AddSettingsPage`), drawn by their `render(view)`.
//!
//! | Node | Props | What it is |
//! | --- | --- | --- |
//! | `ui.settingsList(props, rows)` | `title?` | A card of rows, ruled between them, as the app's pages draw them. |
//! | `ui.settingsRow(props, control?)` | `id`, `title`, `description?` | A row: title and description, the control at the end. |
//! | `ui.switch(props)` | `checked`, `onChange`, `disabled?` | An on/off switch; `onChange` gets `{ checked }`, the new state. |
//! | `ui.button(props)` | `label`, `onPress`, `variant?` (`"primary"`), `disabled?` | A button. |
//! | `ui.segmented(props)` | `value`, `options` (`{ id, label }`), `onChange` | Mutually exclusive buttons, keyed `<key>-<id>`; `onChange` gets `{ value }`. |
//! | `ui.field(props)` | `editor` (`ctx:CreateEditor`), `placeholder?`, `secure?`, `invalid?`, `disabled?`, `onChange?`, `onSubmit?` | A one-line text field over the plugin's editor; `onChange` and `onSubmit` (Enter) get `{ text }`. |
//! | `ui.select(props)` | `value?`, `options` (`{ value, label }`), `placeholder?`, `label?`, `disabled?`, `onChange` | A dropdown; `onChange` gets `{ value }`. |
//!
//! Colour names: `text`, `muted`, `faint`, `accent`, `success`, `warning`, `danger`, `info`,
//! `border`, `border-muted`, `bg`, `layer1`..`layer3`, `hover`.
//!
//! A page's render is memoized on its plugin's version (which moves whenever its code runs),
//! the theme, its fields' text and caret, and which select is open; its time is charged to the
//! plugin's [`super::Budget`] like any other. Fields and selects reach only the plugin's own
//! editors and selects: the plugin being drawn is known here ([`Drawing`]), not taken from props.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use orcflow_ui::palette::{Pal, kit, pal};
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{Color, El, TextEdit, Tx, col, el, row, text, text_input};
use rune_kit::{Select, SelectAppearance, Switch};
use rune_luau::{Data, HostNode, NodeArgs, ScriptOptions};

use super::{MAX_FIELD, Meter, OpenSelect, PluginPage};
use crate::App;
use crate::settings::widgets::{page, section, setting};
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
}

thread_local! {
    static DRAWING: RefCell<Option<Drawing>> = const { RefCell::new(None) };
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
    let plugin = s.plugins.list.iter().find(|pl| pl.contribs.borrow().pages_of(pl.vm()).any(|pg| pg.id == id))?;
    let script = plugin.script.as_ref()?;
    let (title, description, render) = {
        let contribs = plugin.contribs.borrow();
        let PluginPage { title, description, render, .. } = contribs.pages_of(plugin.vm()).find(|pg| pg.id == id)?;
        (title.clone(), description.clone(), render.clone())
    };
    let open = s.plugins.open_select().filter(|o| o.page == id);
    // Its fields' state, by count of edits rather than by text, which may be secret.
    let mut state = std::collections::hash_map::DefaultHasher::new();
    plugin.edits().hash(&mut state);
    for e in plugin.editors() {
        (e.text.len(), e.anchor, e.focus, e.focused).hash(&mut state);
    }
    open.map(|o| &o.key).hash(&mut state);
    let version = script.version() ^ (p.theme as u64).rotate_left(40) ^ p.generation.rotate_left(52) ^ state.finish();
    let drawing = Drawing { plugin: plugin.id().to_owned(), page: id, editors: plugin.editors().to_vec(), open: open.map(|o| o.key.clone()) };
    DRAWING.with_borrow_mut(|d| *d = Some(drawing));
    let body = Meter::timed(&plugin.meter, || script.render_fn::<App>(&format!("settings-page:{id}"), version, p.dark, &render, ()));
    DRAWING.with_borrow_mut(|d| *d = None);
    if let Some(open) = open {
        // Its list, out here: the trigger is inside the memoized render, which may not run.
        select_list(p, plugin.id(), open, layer);
    }
    Some(page(p, &format!("settings-page-{id}"), &title, &description, vec![body]))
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
    let showing = match settings::state(s).page {
        Page::Plugin(id) if settings::state(s).open => Some(id),
        _ => None,
    };
    if s.plugins.open_select().is_some_and(|o| Some(o.page) != showing || !s.plugins.pages().iter().any(|(pg, _)| *pg == o.page)) {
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

/// `ui.field`: a one-line text field over editor `editor.id` of the plugin being drawn.
fn field(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let i = a.data("editor").and_then(|e| e.get("id").as_i64()).ok_or("ui.field needs an editor from ctx:CreateEditor")?;
    let i = usize::try_from(i).map_err(|_| format!("ui.field: no editor {i}"))?;
    DRAWING.with_borrow(|d| {
        let d = d.as_ref().ok_or("ui.field draws only on a settings page")?;
        let edit = d.editors.get(i).ok_or_else(|| format!("ui.field: no editor {i} (make one with ctx:CreateEditor)"))?;
        let key = a.string("key").map_or_else(|| format!("plugin-field-{i}"), str::to_owned);
        let placeholder = cut(a.string("placeholder").unwrap_or_default(), MAX_LABEL);
        let ring = if a.flag("invalid") { p.danger } else { p.border_muted };
        let mut input = text_input(edit, UI)
            .key(key)
            .label(placeholder.clone())
            .placeholder(placeholder, p.muted)
            .max_len(MAX_FIELD)
            .w(220.0)
            .py(8.0)
            .px(10.0)
            .radius(6.0)
            .fill(p.bg_base)
            .border(1.0, ring);
        if a.flag("secure") {
            input = input.secure();
        }
        if a.flag("disabled") {
            return Ok(disabled(input.read_only(true)));
        }
        let plugin = d.plugin.clone();
        input = input.on_edit(move |s: &mut App| s.plugins.editor_mut(&plugin, i));
        let (plugin, on_change) = (d.plugin.clone(), a.press_later("onChange"));
        input = input.on_input_change(move |s: &mut App, tx: &mut Tx| {
            let Some(text) = s.plugins.editor_changed(&plugin, i) else { return };
            if let Some(cb) = &on_change {
                cb.run(s, tx, vec![("text", Data::String(text))]);
            }
        });
        if let Some(on_submit) = a.press_later("onSubmit") {
            let plugin = d.plugin.clone();
            input = input.on_submit(move |s: &mut App, tx: &mut Tx| {
                let text = s.plugins.editor_mut(&plugin, i).text.clone();
                on_submit.run(s, tx, vec![("text", Data::String(text))]);
            });
        }
        Ok(input)
    })
}

/// `ui.select`: the trigger; its list is drawn by [`view`] while it's open.
fn select(a: &mut NodeArgs) -> Result<El, String> {
    let p = p(a);
    let key = a.string("key").unwrap_or("plugin-select").to_owned();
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
