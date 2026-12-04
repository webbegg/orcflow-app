//! Settings › Plugins: each plugin with its version, where it came from and its state; a
//! switch to turn it off (saved in settings) and Reload. Folders that failed to load are listed
//! under it with why.

use orcflow_i18n::t;
use orcflow_plugin::{Life, Permission, Tier};
use orcflow_ui::palette::{Pal, kit};
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{El, Tx, col, row, text};
use rune_kit::Switch;

use super::{Approval, Loaded};
use crate::App;
use crate::settings::widgets::{page, section};

pub fn view(s: &App, p: &Pal) -> El {
    let approved = &s.settings.plugins_trusted;
    let rows: Vec<El> = s.plugins.iter().map(|plugin| plugin_row(p, plugin, plugin.approval(approved))).collect();
    let mut body = Vec::new();
    if rows.is_empty() {
        body.push(text(t!("settings.plugins.empty")).font(UI).color(p.muted));
    } else {
        body.push(section(p, "plugins-list", None, rows));
    }
    if let Some(dir) = &s.plugins.user_dir {
        let hint = t!("settings.plugins.folder").replace("{path}", &dir.display().to_string());
        body.push(text(hint).key("plugins-folder").font(UI).color(p.muted).wrap().selectable(true));
    }
    if !s.plugins.errors.is_empty() {
        let rows = s
            .plugins
            .errors
            .iter()
            .enumerate()
            .map(|(i, (dir, why))| {
                col()
                    .key(format!("plugin-error-{i}"))
                    .w_full()
                    .py(12.0)
                    .gap(2.0)
                    .child(text(dir.clone()).font(UI_MED).color(p.text).truncate())
                    .child(text(why.clone()).font(UI).color(p.danger).wrap())
            })
            .collect();
        body.push(section(p, "plugin-errors", Some(t!("settings.plugins.failed")), rows));
    }
    page(p, "settings-plugins", t!("settings.plugins"), &t!("settings.plugins.desc", name = s.def.name()), body)
}

/// The most characters of an error the Plugins page shows.
const MAX_ERROR: usize = 300;

/// An error's first line as the Plugins page shows it: control characters as spaces, without
/// the characters that reorder text (a file name could otherwise make the line read as
/// something else), cut to `MAX_ERROR` characters.
pub fn one_line(message: &str) -> String {
    let first = message.lines().next().unwrap_or_default();
    let clean: String = first.chars().filter(|c| !reorders(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    match clean.char_indices().nth(MAX_ERROR) {
        Some((at, _)) => format!("{}…", &clean[..at]),
        None => clean,
    }
}

/// Whether `c` reorders the text around it (bidirectional marks, embeddings and isolates).
pub fn reorders(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn permission_label(permission: Permission) -> &'static str {
    match permission {
        Permission::Windows => t!("settings.plugins.permission.windows"),
    }
}

fn state_label(life: Life) -> &'static str {
    match life {
        Life::Running => t!("settings.plugins.state.running"),
        Life::Starting { .. } => t!("settings.plugins.state.starting"),
        Life::Errored => t!("settings.plugins.state.errored"),
        Life::Disabled => t!("settings.plugins.state.off"),
        Life::Stopped => t!("settings.plugins.state.stopped"),
    }
}

fn tier_label(tier: Tier) -> &'static str {
    match tier {
        Tier::Bundled => t!("settings.plugins.tier.bundled"),
        Tier::User => t!("settings.plugins.tier.user"),
        Tier::Dev => t!("settings.plugins.tier.dev"),
    }
}

fn plugin_row(p: &Pal, plugin: &Loaded, approval: Approval) -> El {
    let m = &plugin.plugin.manifest;
    let id = m.id.clone();
    let meta = format!("{} \u{b7} {}", m.version, tier_label(plugin.plugin.tier));
    let mut about = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(row().gap(8.0).child(text(m.name.clone()).key("title").font(UI_MED).color(p.text)).child(text(meta).font(UI).color(p.muted)));
    if !m.description.is_empty() {
        about = about.child(text(m.description.clone()).key("about").font(UI).color(p.muted).wrap());
    }
    // What it may reach outside the app, read before approving it.
    if !m.permissions.is_empty() {
        let reach: Vec<&str> = m.permissions.iter().map(|&perm| permission_label(perm)).collect();
        about = about.child(text(reach.join(" ")).key(format!("plugin-{id}-permissions")).font(UI).color(p.warning_text).wrap());
    }
    // A reload that couldn't read its folder shows while the old code runs.
    let error = plugin.reload_error.as_ref().or(plugin.error.as_ref().filter(|_| plugin.life != Life::Running));
    if let Some(error) = error {
        about = about.child(text(one_line(error)).key(format!("plugin-{id}-error")).font(UI).color(p.danger).wrap().selectable(true));
    }
    let waiting = approval.waiting() && plugin.life != Life::Disabled;
    if waiting {
        about = about.child(text(t!("settings.plugins.approve.desc")).key(format!("plugin-{id}-approval")).font(UI).color(p.muted).wrap());
    }
    let (label, color) = match (approval, plugin.life) {
        (_, Life::Disabled) => (state_label(Life::Disabled), p.muted),
        (Approval::New, _) => (t!("settings.plugins.state.new"), p.warning_text),
        (Approval::Changed, _) => (t!("settings.plugins.state.changed"), p.warning_text),
        (_, Life::Running) => (state_label(Life::Running), p.success),
        (_, Life::Errored) => (state_label(Life::Errored), p.danger),
        (_, life) => (state_label(life), p.muted),
    };
    let status = text(label).key(format!("plugin-{id}-status")).font(UI).color(color);
    let (approve_id, digest) = (id.clone(), plugin.plugin.digest.clone());
    let approve = row()
        .key(format!("plugin-{id}-approve"))
        .role("button")
        .label(format!("{} {}", t!("settings.plugins.approve"), m.name))
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .fill(p.q.submit)
        .border(1.0, p.q.submit_ring)
        .on_press_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            let (id, digest) = (approve_id.clone(), digest.clone());
            s.change_settings(|p| {
                p.plugins_trusted.insert(id, digest);
            });
        })
        .child(text(t!("settings.plugins.approve")).font(UI_MED).color(p.q.submit_text));
    let reload_id = id.clone();
    let reload = row()
        .key(format!("plugin-{id}-reload"))
        .role("button")
        .label(format!("{} {}", t!("settings.plugins.reload"), m.name))
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .border(1.0, p.border_muted)
        .hover(p.hover)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            s.plugins.reload(&reload_id);
        })
        .child(text(t!("settings.plugins.reload")).font(UI).color(p.text));
    let toggle_id = id.clone();
    let switch = Switch::new(plugin.life != Life::Disabled)
        .web()
        .on_toggle_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            let id = toggle_id.clone();
            s.change_settings(|p| {
                if !p.plugins_disabled.remove(&id) {
                    p.plugins_disabled.insert(id);
                }
            });
        })
        .build(kit(p))
        .key(format!("plugin-{id}-switch"))
        .label(m.name.clone());
    let action = if waiting { Some(approve) } else { (plugin.life != Life::Disabled).then_some(reload) };
    let controls = row().gap(12.0).center_y().child(status).children(action).child(switch);
    let key = format!("setting-plugin-{id}");
    let mark = crate::settings::search::reveal_mark(p, &key, 12.0);
    row().key(key).w_full().py(16.0).gap(16.0).center_y().children(mark).child(about).child(controls)
}
