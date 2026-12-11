//! Find.
//!
//! Find text in what is shown, a match at a time: the bar `sleipnir_editor::find::FindBar` over
//! the state `Find` the app holds.
//!
//! The first section is the bar at rest in four states side by side, each over the code ground:
//! nothing typed, "3 of 12", "No results" and a capped search ("3 of 10000+"). Their handlers do
//! nothing (as the other pages' states), so a still of them takes no focus.
//!
//! The second is live, over a short text in the code face. The bar is open as the page opens, its
//! query already searched: every match is washed, the active one stronger (`look.found` and
//! `look.found_active`, as the code view draws them). Type to search (the matches follow each
//! keystroke), Enter and Shift+Enter step (held, each repeat steps; the active match wraps past
//! either end), Escape or Close shuts the bar and gives the text its focus back; the Find button
//! or the primary modifier with F (⌘F, Ctrl+F) over the text opens it again, or, with it open,
//! selects the query. The text is plain data, not a `CodeView`: the page shows what `Find`
//! gives, which the view takes as it is.
//!
//! The state sits in a kernel slot (`FIND`) the live bar fills as it mounts: until then the page
//! draws its start values, so it needs no feature in `lib.rs`. Nothing ticks by itself, so a
//! still of the page, its golden, is at rest.
//!
//! Keys: the states `find-empty`, `find-some`, `find-none` and `find-capped` (each a bar, its
//! tile `<key>-tile`, its host `<key>-host`), the live bar `find-live-bar` in `find-live`, the
//! Find button `find-toggle`, the text `find-text` (its body `find-body`).

use rune::{Cx, El, KeyEvent, Span, TextEdit, Tx, col, rich};
use sleipnir_editor::find::{FIND_MAX, Find, FindBar, opens};
use sleipnir_editor::look::CodeLook;
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::focus::FocusExt;
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// A state's host: wide and tall enough for the bar and its margins, on the code ground.
const STATE_W: f32 = 400.0;
const STATE_H: f32 = 48.0;
/// The live host's widest, and the room it holds above the text for the bar to float in.
const LIVE_W: f32 = 640.0;
const BAR_ROOM: f32 = 48.0;
/// How far a match's wash reaches past its letters.
const MARK_PAD: f32 = 1.0;
const LIVE_BAR: &str = "find-live-bar";
const READER: &str = "find-text";
/// What the query is at the start.
const START: &str = "match";
/// The text the live bar searches: a few lines of what the bar does, with words that the fold
/// finds past their case and accents (café, Straße).
const TEXT: &str = "Find looks through the whole text for what you type and lights every match; the active match is the strong one.\n\
The bar counts them, so you know how far you are: three of twelve, or none at all.\n\
\n\
Enter goes to the next match and Shift+Enter to the one before it. Held down, they keep going, and past the last match the bar wraps around to the first.\n\
\n\
Case never matters, and neither do accents when you type none: Café is found by cafe, and Straße by STRASSE.\n\
Escape closes the bar and gives the text its focus back.";

/// The page's state: whether the bar is open, its query and what the query finds in [`TEXT`].
pub struct FindPage {
    open: bool,
    edit: TextEdit,
    find: Find,
}

impl Default for FindPage {
    fn default() -> Self {
        let mut page = Self { open: true, edit: TextEdit::new(START), find: Find::default() };
        page.search();
        page
    }
}

impl FindPage {
    /// Searches [`TEXT`] for the query in the field.
    fn search(&mut self) {
        self.find.set_query(&self.edit.text, TEXT);
    }
}

/// The page's state, put in the kernel's slots as the live bar mounts.
static FIND: Slot<FindPage> = Slot::new();

fn state(s: &mut App) -> &mut FindPage {
    s.kernel.slots.get_or_default(&FIND)
}

/// Opens the bar, or with it open selects its query and asks for the field's focus again.
fn open(s: &mut App, tx: &mut Tx) {
    let st = state(s);
    if st.open {
        let end = st.edit.text.len();
        st.edit.set_selection(0, end);
        FindBar::focus(tx, LIVE_BAR);
    } else {
        st.open = true;
    }
}

/// The primary modifier with F, over the text or the bar's buttons.
fn keys(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let hit = opens(ev);
    if hit {
        open(s, tx);
    }
    hit
}

/// One state of the bar at rest: `query` typed, `active` of `total` found.
fn rest(t: Theme, look: &CodeLook, key: &str, caption: &str, query: &str, found: (Option<usize>, usize, bool)) -> El {
    let bar = FindBar::new(key, &TextEdit::new(query)).counts(found.0, found.1, found.2).build(t);
    let host = col().key(format!("{key}-host")).w(STATE_W).h(STATE_H).radius(RADIUS.lg).fill(look.ground).child(bar);
    col().key(format!("{key}-tile")).gap(SPACE.xs).child(t.typeset(TextRole::Label, caption).key(format!("{key}-caption"))).child(host)
}

/// The four states side by side.
fn states(t: Theme, look: &CodeLook) -> El {
    tiles(
        "find-states",
        vec![
            rest(t, look, "find-empty", "Nothing typed", "", (None, 0, false)),
            rest(t, look, "find-some", "3 of 12", "match", (Some(2), 12, false)),
            rest(t, look, "find-none", "No results", "zebra", (None, 0, false)),
            rest(t, look, "find-capped", "Capped", "e", (Some(2), FIND_MAX, true)),
        ],
    )
}

/// [`TEXT`] in the code face with the matches washed, the active one stronger.
fn body(look: &CodeLook, st: &FindPage) -> El {
    let spans = if st.open {
        let wash = |i: usize| if st.find.active() == Some(i) { look.found_active } else { look.found };
        st.find.matches().iter().enumerate().map(|(i, m)| Span::new(m.start, m.end).bg(wash(i), MARK_PAD)).collect()
    } else {
        Vec::new()
    };
    rich(TEXT, spans).key("find-body").font(look.mono).color(look.plain)
}

/// The text with its bar over the top trailing corner while open.
fn live(t: Theme, look: &CodeLook, st: &FindPage) -> El {
    let reader = col()
        .key(READER)
        .role("group")
        .label("Text to search")
        .w_full()
        .px(SPACE.md)
        .pt(BAR_ROOM)
        .pb(SPACE.md)
        .radius(RADIUS.lg)
        .focusable(true)
        .focus_inset(t.p)
        .child(body(look, st));
    let mut host = col().key("find-live").w_full().max_w(LIVE_W).radius(RADIUS.lg).fill(look.ground).on_key(keys).child(reader);
    if st.open {
        host = host.child(
            FindBar::new(LIVE_BAR, &st.edit)
                .found(&st.find)
                .on_edit(|s: &mut App| &mut state(s).edit)
                .on_change(|s: &mut App, _: &mut Tx| state(s).search())
                .on_step(|s: &mut App, forward: bool, _: &mut Tx| {
                    state(s).find.step(forward);
                })
                .on_close(|s: &mut App, tx: &mut Tx| {
                    state(s).open = false;
                    tx.focus(READER, true);
                })
                .build(t),
        );
    }
    host
}

/// The Find button, pressed while the bar is open.
fn toggle(t: Theme, open_now: bool) -> El {
    Button::new("Find")
        .variant(ButtonVariant::Neutral)
        .pressed(open_now)
        .on_press(|s: &mut App, tx: &mut Tx| {
            let st = state(s);
            if st.open {
                st.open = false;
                tx.focus(READER, false);
            } else {
                open(s, tx);
            }
        })
        .build(t.k)
        .key("find-toggle")
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let look = CodeLook::new(t);
    let start;
    let st = match s.kernel.slots.try_get(&FIND) {
        Some(st) => st,
        None => {
            start = FindPage::default();
            &start
        }
    };
    let demo = col().key("find-demo").items_start().w_full().gap(SPACE.md).child(toggle(t, st.open)).child(live(t, &look, st));
    page(
        t,
        "editor-find",
        "Find",
        "Find text in what is shown, a match at a time.",
        vec![
            section(t, "section-states", "At rest: nothing typed, 3 of 12, no results, capped", states(t, &look)),
            section(t, "section-live", "Live: type to search; Enter and Shift+Enter step; Escape closes; the primary modifier with F opens", demo),
        ],
    )
}

#[cfg(test)]
mod tests;
