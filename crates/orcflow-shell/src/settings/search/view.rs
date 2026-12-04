//! The rail's search field and its results.

use orcflow_i18n::t;
use orcflow_ui::palette::Pal;
use orcflow_ui::scroller::scroller;
use orcflow_ui::style::{UI, UI_MED};
use rune::{Color, El, Tx, col, el, row, text, text_input};

use super::{Entry, clear, field_key, highlighted_index, open, shown, submit};
use crate::App;
use crate::settings::{state, state_mut};

/// The field: 28 pt, filled once hovered, focused or typed in.
pub fn field(s: &App, p: &Pal) -> El {
    let q = &state(s).find.query;
    let lit = q.focused || !q.text.is_empty();
    let clear_button = (!q.text.is_empty()).then(|| {
        row()
            .key("settings-search-clear")
            .role("button")
            .label(t!("settings.search.clear"))
            .size(20.0, 20.0)
            .center()
            .radius(4.0)
            .hover(p.layer3)
            .on_press_tx(|s: &mut App, tx: &mut Tx| {
                tx.instant();
                clear(s);
                state_mut(s).find.query.focused = true;
            })
            .child(text("×").font(UI).color(p.muted))
    });
    let input = text_input(q, UI)
        .key("settings-search-input")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.text)
        .placeholder(t!("settings.search.placeholder"), p.muted)
        .label(t!("settings.search.placeholder"))
        .on_edit(|s: &mut App| &mut state_mut(s).find.query)
        .on_input_key(field_key)
        .on_submit(submit)
        .on_input_change(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            state_mut(s).find.highlighted = None;
            tx.scroll_to_instant("settings-results-scroll", 0.0, 0.0);
        });
    row()
        .key("settings-search")
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(if lit { p.layer1 } else { Color::TRANSPARENT })
        .hover(p.layer1)
        .border(1.0, if q.focused { p.border_muted } else { Color::TRANSPARENT })
        .child(input)
        .children(clear_button)
}

/// The results, in place of the rail's pages: Pages, then Settings, each under its heading.
pub fn results(s: &App, p: &Pal) -> El {
    let (list, more) = shown(s);
    if list.is_empty() {
        let query = state(s).find.query.text.trim().to_owned();
        return col()
            .key("settings-results")
            .w_full()
            .py(24.0)
            .px(8.0)
            .child(text(t!("settings.search.empty", query = query)).key("settings-search-empty").font(UI).color(p.muted).wrap());
    }
    let at = highlighted_index(&list, state(s).find.highlighted.as_deref());
    let mut body = col().key("settings-results-list").w_full().gap(1.0);
    let mut heading = None;
    for (i, e) in list.iter().enumerate() {
        let group = if e.top { t!("settings.search.group.pages") } else { t!("settings.search.group.settings") };
        if heading != Some(group) {
            heading = Some(group);
            body = body.child(
                text(group)
                    .key(format!("settings-results-{}", if e.top { "pages" } else { "settings" }))
                    .font(UI_MED)
                    .color(p.muted)
                    .px(8.0)
                    .pt(if i == 0 { 0.0 } else { 12.0 })
                    .pb(4.0),
            );
        }
        body = body.child(result(p, i, e, i == at));
    }
    let footer = more.then(|| text(t!("settings.search.refine")).key("settings-results-more").font(UI).color(p.muted).wrap().px(8.0).pt(8.0));
    let content = col().w_full().child(body).children(footer);
    col()
        .key("settings-results")
        .role("listbox")
        .label(t!("settings.search.placeholder"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(scroller("settings-results-scroll").build::<App>(p, col().w_full().grow(1.0).min_h(0.0), content))
}

fn result(p: &Pal, i: usize, e: &Entry, on: bool) -> El {
    let entry = e.clone();
    let id = e.id.clone();
    let mut r = row()
        .key(format!("settings-result-{i}"))
        .role("option")
        .label(e.title.clone())
        .focus_selected(on)
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if on { p.layer3 } else { Color::TRANSPARENT })
        .hover(if on { p.layer3 } else { p.layer1 })
        .on_hover_change(move |s: &mut App, inside: bool, tx: &mut Tx| {
            if inside && state(s).find.highlighted.as_deref() != Some(id.as_str()) {
                tx.instant();
                state_mut(s).find.highlighted = Some(id.clone());
            }
        })
        .on_press_tx(move |s: &mut App, tx: &mut Tx| open(s, &entry, tx))
        .child(text(e.title.clone()).font(UI).color(p.text).truncate().shrink().min_w(0.0));
    if !e.top && !e.where_.is_empty() {
        r = r.child(el().grow(1.0)).child(text(e.where_.clone()).font(UI).color(p.muted).truncate().shrink().min_w(0.0));
    }
    r
}
