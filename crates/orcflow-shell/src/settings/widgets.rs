//! The settings rows and their controls, as the reference's settings pages draw them.

use orcflow_ui::palette::{Pal, kit};
use orcflow_ui::style::{H2, HOVER_FADE, UI, UI_MED};
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::{Select, SelectAppearance, Switch};

use super::{state, state_mut};
use crate::App;

/// A page: its title, a muted line under it, and its body.
pub fn page(p: &Pal, key: &str, title: &str, desc: &str, body: Vec<El>) -> El {
    page_with(p, key, title, desc, None, body)
}

/// A [`page`] with `actions` at the end of its header, centred on its title and description.
pub fn page_with(p: &Pal, key: &str, title: &str, desc: &str, actions: Option<El>, body: Vec<El>) -> El {
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(text(title.to_owned()).font(H2).color(p.text).role("heading"))
        .child(text(desc.to_owned()).font(UI).color(p.muted).wrap());
    let actions = actions.map(|a| row().key(format!("{key}-actions")).gap(8.0).center_y().child(a));
    let header = row().key(format!("{key}-header")).w_full().gap(16.0).child(about).children(actions);
    col().key(key.to_owned()).w_full().gap(24.0).pt(48.0).pb(80.0).child(header).children(body)
}

/// A titled card of rows, ruled between them.
pub fn section(p: &Pal, key: &str, title: Option<&str>, rows: Vec<El>) -> El {
    let n = rows.len();
    let mut card = col().key(format!("{key}-card")).w_full().px(20.0).radius(8.0).fill(p.layer1).border(1.0, p.border_muted);
    for (i, r) in rows.into_iter().enumerate() {
        card = card.child(r);
        if i + 1 < n {
            card = card.child(el().w_full().h(1.0).fill(p.border_muted));
        }
    }
    let title = title.map(|t| text(t.to_owned()).font(UI_MED).color(p.text));
    col().key(key.to_owned()).w_full().gap(12.0).children(title).child(card)
}

/// One row: title and description on the leading side, the control on the trailing side.
pub fn setting(p: &Pal, key: &str, title: &str, desc: &str, control: El) -> El {
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(title.to_owned()).key("title").font(UI_MED).color(p.text))
        .child(text(desc.to_owned()).key("about").font(UI).color(p.muted).wrap());
    let key = format!("setting-{key}");
    let mark = super::search::reveal_mark(p, &key, 12.0);
    row().key(key).w_full().py(16.0).gap(16.0).center_y().children(mark).child(about).child(control)
}

/// An on/off switch.
pub fn switch(p: &Pal, key: &str, on: bool, flip: fn(&mut App)) -> El {
    Switch::new(on)
        .web()
        .on_toggle_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            flip(s);
        })
        .build(kit(p))
        .key(format!("setting-{key}-switch"))
        .labelled_by("title")
        .described_by("about")
}

/// A row of mutually exclusive buttons (a radio group), keyed `{key}-{id}`.
pub fn segmented(p: &Pal, key: &str, options: &[(&'static str, String)], current: &str, pick: fn(&mut App, &str)) -> El {
    let mut group = row().key(format!("{key}-group")).role("radiogroup").focus_group().gap(2.0).padding(2.0).radius(8.0).fill(p.layer2);
    for &(id, ref label) in options {
        let on = id == current;
        group = group.child(
            el().key(format!("{key}-{id}"))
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
                .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                    // Colours and motion settings take effect at once, not through a fade.
                    tx.instant();
                    pick(s, id);
                })
                .child(text(label.clone()).font(UI).color(if on { p.text } else { p.muted })),
        );
    }
    group
}

/// A select over `(id, label)` options; its open list goes into `layer`.
#[allow(clippy::too_many_arguments)] // Same shape as every other row control, plus the layer.
pub fn select(
    s: &App,
    p: &Pal,
    key: &'static str,
    label: &str,
    options: Vec<(String, String)>,
    current: &str,
    pick: fn(&mut App, &str, &mut Tx),
    layer: &mut Vec<El>,
) -> El {
    let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
    let shown = options.iter().find(|(id, _)| id == current).map(|(_, l)| l.as_str());
    let choose_from = options.clone();
    Select::new(key, &labels)
        .label(label.to_owned())
        .current(shown)
        .appearance(SelectAppearance::Field)
        .width(220.0)
        .open(state(s).select == Some(key))
        .on_toggle(move |s: &mut App| {
            let st = state_mut(s);
            st.select = if st.select == Some(key) { None } else { Some(key) };
        })
        .on_close(|s: &mut App| state_mut(s).select = None)
        .on_choose(move |s: &mut App, picked: &str, tx: &mut Tx| {
            state_mut(s).select = None;
            if let Some((id, _)) = choose_from.iter().find(|(_, l)| l == picked) {
                tx.instant();
                pick(s, id, tx);
            }
        })
        .build(kit(p), layer)
}

/// A one-line text field, 220 points wide, drawn in `style`.
pub fn text_field(p: &Pal, key: &str, placeholder: &str, edit: &TextEdit, style: TextStyle, field: fn(&mut App) -> &mut TextEdit) -> El {
    text_input(edit, style)
        .key(key.to_owned())
        .label(placeholder.to_owned())
        .placeholder(placeholder.to_owned(), p.muted)
        .w(220.0)
        .py(8.0)
        .px(10.0)
        .radius(6.0)
        .fill(p.bg_base)
        .border(1.0, p.border_muted)
        .on_edit(field)
}
