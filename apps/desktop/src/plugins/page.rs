//! Settings › Plugins: each plugin with its version, where it came from and its state; a
//! switch to turn it off (saved in settings) and Reload. Folders that failed to load are listed
//! under it with why.

use orcflow_i18n::t;
use orcflow_plugin::{Life, Tier};
use orcflow_ui::palette::{Pal, kit};
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{El, Tx, col, row, text};
use rune_kit::Switch;

use super::Loaded;
use crate::App;
use crate::settings::widgets::{page, section};

pub fn view(s: &App, p: &Pal) -> El {
    let rows: Vec<El> = s.plugins.iter().map(|plugin| plugin_row(p, plugin)).collect();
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
    page(p, "settings-plugins", t!("settings.plugins"), t!("settings.plugins.desc"), body)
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

fn plugin_row(p: &Pal, plugin: &Loaded) -> El {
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
    if let Some(error) = plugin.error.as_ref().filter(|_| plugin.life != Life::Running) {
        let first = error.lines().next().unwrap_or_default().to_owned();
        about = about.child(text(first).key(format!("plugin-{id}-error")).font(UI).color(p.danger).wrap().selectable(true));
    }
    let status = text(state_label(plugin.life))
        .key(format!("plugin-{id}-status"))
        .font(UI)
        .color(match plugin.life {
            Life::Running => p.success,
            Life::Errored => p.danger,
            _ => p.muted,
        });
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
    let controls = row().gap(12.0).center_y().child(status).children((plugin.life != Life::Disabled).then_some(reload)).child(switch);
    row().key(format!("setting-plugin-{id}")).w_full().py(16.0).gap(16.0).center_y().child(about).child(controls)
}
