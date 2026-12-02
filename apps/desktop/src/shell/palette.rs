//! The command palette: every enabled command, filtered by what is typed, run with Enter or a
//! click. A kernel overlay in the `dialogs` layer; Rune's `modal` traps focus and dismisses it
//! on Escape or a click outside.

use orcflow_i18n::t;
use orcflow_kernel::{CommandEntry, OverlayEntry, OverlayEvent, OverlayKind, Slot};
use orcflow_ui::palette::{Elevate as _, Pal, pal};
use orcflow_ui::style::{INSTANT, UI, UI_SMALL};
use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, col, el, row, text, text_input};

use crate::App;

pub const ID: &str = "palette";
const WIDTH: f32 = 560.0;
const ROW_H: f32 = 32.0;
const MAX_ROWS: usize = 10;

#[derive(Default)]
pub struct Palette {
    pub open: bool,
    pub query: TextEdit,
    selected: usize,
    /// The query `selected` was picked under: typing resets the selection to the first row.
    selected_for: String,
}

impl Palette {
    pub fn selected(&self) -> usize {
        if self.selected_for == self.query.text { self.selected } else { 0 }
    }

    fn select(&mut self, i: usize) {
        self.selected = i;
        self.selected_for = self.query.text.clone();
    }
}

pub static PALETTE: Slot<Palette> = Slot::new();

fn state(s: &App) -> &Palette {
    s.kernel.slots.get(&PALETTE)
}

fn state_mut(s: &mut App) -> &mut Palette {
    s.kernel.slots.get_mut(&PALETTE)
}

/// Whether every whitespace-separated word of `query` is in `title` or `id`, ignoring case.
pub fn matches(query: &str, title: &str, id: &str) -> bool {
    let hay = format!("{} {}", title.to_lowercase(), id.to_lowercase());
    query.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
}

/// The commands the palette lists for the current query, in palette order.
pub fn entries(s: &App) -> Vec<CommandEntry<App>> {
    let query = &state(s).query.text;
    s.kernel
        .commands
        .enabled(s)
        .filter(|c| !c.hidden && matches(query, c.title_for(s), c.id))
        .copied()
        .collect()
}

/// Opens the palette, empty, and focuses its field.
pub fn open(s: &mut App, tx: &mut Tx) {
    show(s);
    tx.focus("palette-input", false);
}

/// Opens the palette, empty, without moving focus.
pub fn show(s: &mut App) {
    *state_mut(s) = Palette { open: true, ..Palette::default() };
    s.kernel.step_overlay(OverlayEvent::Push(OverlayEntry::new(ID, OverlayKind::Dialog)));
}

pub fn close(s: &mut App) {
    state_mut(s).open = false;
    s.kernel.step_overlay(OverlayEvent::Close(ID));
}

fn run(s: &mut App, cmd: CommandEntry<App>, tx: &mut Tx) {
    close(s);
    (cmd.run)(s, tx);
}

fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let n = entries(s).len();
    let p = state_mut(s);
    let at = p.selected();
    match ev.key {
        Key::Down if n > 0 => p.select((at + 1) % n),
        Key::Up if n > 0 => p.select((at + n - 1) % n),
        Key::Enter => {
            let pick = entries(s).get(at).copied();
            if let Some(cmd) = pick {
                run(s, cmd, tx);
            }
        }
        _ => return false,
    }
    true
}

/// The overlay's render: nothing while closed.
pub fn render(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    let st = state(s);
    if !st.open {
        return Vec::new();
    }
    let p = pal(crate::settings::dark(s, cx));
    let list = entries(s);
    let selected = st.selected().min(list.len().saturating_sub(1));
    let input = text_input(&st.query, UI)
        .key("palette-input")
        .label(t!("palette.placeholder"))
        .placeholder(t!("palette.placeholder"), p.muted)
        .w_full()
        .h(40.0)
        .px(14.0)
        .on_edit(|s: &mut App| &mut state_mut(s).query);
    let rows = col()
        .key("palette-list")
        .role("listbox")
        .w_full()
        .padding(6.0)
        .children(list.iter().take(MAX_ROWS).enumerate().map(|(i, c)| row_el(s, p, *c, i == selected)));
    let empty = list.is_empty().then(|| text(t!("palette.empty")).font(UI).color(p.muted).padding(14.0));
    let card = col()
        .key("palette")
        .role("dialog")
        .label(t!("palette.title"))
        .w(WIDTH)
        .radius(12.0)
        .fill(p.bg_base)
        .border(1.0, p.border_muted)
        .elevate(p.overlay)
        .clip_rounded(12.0)
        .on_key_preview(key)
        .modal_tx(true, |s: &mut App, _: &mut Tx| close(s))
        .child(input)
        .child(el().w_full().h(1.0).fill(p.border_muted))
        .child(rows)
        .children(empty);
    // In a column the cross axis is horizontal: `center_y` centres the card across.
    let scrim = rune::Color::BLACK.alpha(if p.dark { 0.35 } else { 0.15 });
    vec![col().key("palette-layer").absolute(0.0, 0.0).w_full().h_full().fill(scrim).center_y().pt(96.0).child(card)]
}

fn row_el(s: &App, p: &Pal, c: CommandEntry<App>, selected: bool) -> El {
    let label = crate::keymap::label(s, &c);
    let keys = (!label.is_empty()).then(|| text(label).font(UI_SMALL).color(p.muted));
    row()
        .key(format!("palette-row-{}", c.id))
        .role("option")
        .w_full()
        .h(ROW_H)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .fill(if selected { p.pressed } else { rune::Color::TRANSPARENT })
        .hover(p.hover)
        .hover_motion(INSTANT, INSTANT)
        .on_press_tx(move |s: &mut App, tx: &mut Tx| run(s, c, tx))
        .child(text(c.title_for(s)).font(UI).color(p.text).grow(1.0))
        .children(keys)
}
