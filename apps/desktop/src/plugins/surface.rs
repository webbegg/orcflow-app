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
//!
//! Colour names: `text`, `muted`, `faint`, `accent`, `success`, `warning`, `danger`, `info`,
//! `border`, `border-muted`, `bg`, `layer1`..`layer3`, `hover`.
//!
//! A page's render is memoized on its plugin's version (which moves whenever its code runs)
//! and the theme, and its time is charged to the plugin's [`super::Budget`] like any other.

use std::rc::Rc;

use orcflow_ui::palette::{Pal, kit, pal};
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{Color, El, col, el, row, text};
use rune_kit::Switch;
use rune_luau::{Data, HostNode, NodeArgs, ScriptOptions};

use super::{Meter, PluginPage};
use crate::App;
use crate::settings::widgets::{page, section, setting};
use crate::settings::{self, Page};

/// Labels and options kept of a segmented control.
const MAX_OPTIONS: usize = 12;
const MAX_LABEL: usize = 40;

/// The palette, text style and nodes every plugin VM starts with.
pub fn options(options: ScriptOptions) -> ScriptOptions {
    let options = options.palette(Rc::new(color)).text(UI, [440.0, 530.0, 600.0, 700.0]);
    [
        HostNode::new("settingsList", settings_list),
        HostNode::new("settingsRow", settings_row),
        HostNode::new("switch", switch),
        HostNode::new("button", button),
        HostNode::new("segmented", segmented),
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

/// Settings page `id` of a running plugin, drawn; `None` once it's gone.
pub fn view(s: &App, p: &Pal, id: &str) -> Option<El> {
    let plugin = s.plugins.list.iter().find(|pl| pl.life == super::Life::Running && pl.contribs.borrow().pages.iter().any(|pg| pg.id == id))?;
    let script = plugin.script.as_ref()?;
    let (title, description, render) = {
        let contribs = plugin.contribs.borrow();
        let PluginPage { title, description, render, .. } = contribs.pages.iter().find(|pg| pg.id == id)?;
        (title.clone(), description.clone(), render.clone())
    };
    let version = script.version() ^ (p.theme as u64).rotate_left(40) ^ p.generation.rotate_left(52);
    let body = Meter::timed(&plugin.meter, || script.render_fn::<App>(&format!("settings-page:{id}"), version, p.dark, &render, ()));
    Some(page(p, &format!("settings-page-{id}"), &title, &description, vec![body]))
}

/// Leaves a plugin's settings page that is no longer there (its plugin stopped) for Plugins.
pub fn leave_missing_page(s: &mut App) -> bool {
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
