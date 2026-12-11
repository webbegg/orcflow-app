//! Settings › Notifications: where toasts stack and how long they stay, a sample to see both,
//! and the toasts shown so far, newest first.

use rune::{El, Tx, col, icon, row, text};
use sleipnir_i18n::t;
use sleipnir_settings::Corner;
use sleipnir_ui::feedback::toast_icon;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;
use sleipnir_ui::style::{HOVER_FADE, UI, UI_MED};

use super::widgets::{page, section, segmented, select, setting};
use crate::App;
use crate::shell::toast;

/// The durations offered, in seconds; `0` keeps a toast until it's closed.
const SECS: [&str; 4] = ["2", "4", "8", "0"];

pub fn view(s: &App, p: &Pal, layer: &mut Vec<El>) -> El {
    let spots = Corner::ALL.iter().map(|c| (c.name().to_owned(), super::shortcuts::corner_label(*c).to_owned())).collect();
    let spot = select(s, p, "settings-toast-spot", t!("settings.toast_spot"), spots, s.settings.toast_spot.name(), pick_spot, layer);
    let secs: Vec<_> = SECS
        .iter()
        .map(|&id| {
            let label = if id == "0" { t!("settings.toast_secs.until_closed").to_owned() } else { t!("settings.toast_secs.n").replace("{n}", id) };
            (id, label)
        })
        .collect();
    let current = s.settings.toast_secs.to_string();
    let rows = vec![
        setting(p, "toast-spot", t!("settings.toast_spot"), t!("settings.toast_spot.desc"), spot),
        setting(
            p,
            "toast-secs",
            t!("settings.toast_secs"),
            t!("settings.toast_secs.desc"),
            segmented(p, "toast-secs", &secs, &current, |s, id| {
                if let Ok(n) = id.parse() {
                    s.change_settings(|p| p.toast_secs = n);
                }
            }),
        ),
    ];
    let sample = button(p, "notifications-sample", t!("settings.notifications.sample"), |s| {
        let sample = toast::Notice::new(t!("settings.notifications.sample.title")).body(t!("settings.notifications.sample.body"));
        toast::show(s, sample.kind(toast::Kind::Info));
    });
    let past = toast::history(s);
    let clear = (!past.is_empty()).then(|| button(p, "notifications-clear", t!("settings.notifications.clear"), toast::clear_history));
    let recent = if past.is_empty() {
        vec![text(t!("settings.notifications.empty")).key("notifications-empty").font(UI).color(p.muted).py(16.0)]
    } else {
        past.iter().map(|n| entry(p, n)).collect()
    };
    let heading = row()
        .key("notifications-recent-header")
        .w_full()
        .center_y()
        .gap(12.0)
        .child(text(t!("settings.notifications.recent")).font(UI_MED).color(p.text).grow(1.0))
        .children(clear);
    page(
        p,
        "settings-notifications",
        t!("settings.notifications"),
        t!("settings.notifications.desc"),
        vec![
            section(p, "notifications-list", None, rows),
            row().w_full().justify_end().child(sample),
            col().w_full().gap(12.0).child(heading).child(section(p, "notifications-recent", None, recent)),
        ],
    )
}

fn pick_spot(s: &mut App, id: &str, _: &mut Tx) {
    s.change_settings(|p| p.toast_spot = Corner::parse(Some(id)));
}

/// One past toast: its kind's icon, as the toast's card drew it, and its title over its body.
fn entry(p: &Pal, n: &toast::Past) -> El {
    // Only inks are read from the theme, so the window's scale does not matter.
    let lead = toast_icon(Theme::new(p, 1.0), n.kind.tone())
        .map(|(glyph, color)| row().key(format!("notification-{}-icon", n.id)).w(16.0).h(20.0).center().child(icon(glyph, 16.0).color(color)));
    let body = (!n.body.is_empty()).then(|| text(n.body.clone()).font(UI).color(p.muted).wrap().w_full());
    let words = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(text(n.title.clone()).font(UI_MED).color(p.text).wrap().w_full()).children(body);
    row().key(format!("notification-{}", n.id)).w_full().py(12.0).gap(10.0).children(lead).child(words)
}

/// A quiet outlined button, as Shortcuts' "Reset to defaults".
fn button(p: &Pal, key: &'static str, label: &str, run: fn(&mut App)) -> El {
    row()
        .key(key)
        .role("button")
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .border(1.0, p.border_muted)
        .hover(p.hover)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            run(s);
        })
        .child(text(label.to_owned()).font(UI).color(p.text))
}
