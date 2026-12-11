//! Words.
//!
//! A status word that rises into place ([`Drum`]) and a word that glides to a new one
//! ([`InlineSwap`]), each live: a button gives it its next word. The old word leaves before the
//! new one arrives, and a change that only adds letters at the end (`Thinking` →
//! `Thinking hard`, `Copy` → `Copy all`) leaves the word where it is. Under Reduce motion the
//! drum lands at once; the swap's width does, and its words still crossfade briefly. A still of the page (its golden) shows the words at rest.
//!
//! The words' state sits in a kernel slot ([`WORDS`]) that the first press fills: until then the
//! page draws its first words, so the page needs no feature in `lib.rs`.

use rune::{Cx, El, Tx, col, el, row};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::typography::drum::Drum;
use sleipnir_ui::typography::inline_swap::InlineSwap;

use crate::page::{page, section, tiles};

/// The status words the drum goes through, then round again: the second only extends the first.
const STATUSES: [&str; 4] = ["Thinking", "Thinking hard", "Reading files", "Done"];
/// The words of the swap: the second only extends the first, the third replaces it.
const ACTIONS: [&str; 3] = ["Copy", "Copy all", "Copied"];

/// The width of the stage each piece sits on.
const STAGE_W: f32 = 280.0;
/// The gap before a heading's drum.
const HEADING_LEAD: f32 = 8.0;

/// Which word each piece shows.
#[derive(Default)]
struct WordsState {
    status: usize,
    action: usize,
}

/// The page's state, put in the kernel's slots by the first press.
static WORDS: Slot<WordsState> = Slot::new();

/// The words the page shows now: the first ones until a press.
fn current(s: &App) -> (&'static str, &'static str) {
    let (status, action) = s.kernel.slots.try_get(&WORDS).map_or((0, 0), |w| (w.status, w.action));
    (STATUSES[status % STATUSES.len()], ACTIONS[action % ACTIONS.len()])
}

/// A button that gives a piece its next word.
fn next(t: Theme, key: &str, label: &str, step: fn(&mut WordsState)) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut App, _: &mut Tx| step(s.kernel.slots.get_or_default(&WORDS)))
        .build(t.k)
        .key(key.to_owned())
}

fn next_status(w: &mut WordsState) {
    w.status = (w.status + 1) % STATUSES.len();
}

fn next_action(w: &mut WordsState) {
    w.action = (w.action + 1) % ACTIONS.len();
}

/// A raised panel the piece sits in, under its caption.
fn stage(t: Theme, key: &str, caption: &str, piece: El) -> El {
    let panel = el()
        .key(format!("{key}-stage"))
        .w(STAGE_W)
        .px(SPACE.md)
        .py(SPACE.sm)
        .radius(RADIUS.md)
        .fill(t.k.c.bg_base)
        .border(t.hair, t.border_muted())
        .child(piece);
    col().key(key.to_owned()).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(panel)
}

fn drums(t: Theme, status: &str) -> El {
    let plain = row()
        .gap(SPACE.xs)
        .center_y()
        .child(t.typeset(TextRole::Row, "Agent is").key("words-agent"))
        .child(Drum::new("words-status", status).build(t));
    let heading = row()
        .center_y()
        .child(t.typeset(TextRole::Title, "Run").key("words-run"))
        .child(Drum::new("words-heading", status).role(TextRole::Title).tone(Tone::Accent).lead(HEADING_LEAD).build(t));
    let pieces = tiles(
        "words-drums",
        vec![stage(t, "words-plain", "A status word, in a row", plain), stage(t, "words-title", "In the accent, after a heading", heading)],
    );
    col().key("words-drum-demo").gap(SPACE.lg).child(pieces).child(row().key("words-drum-controls").child(next(
        t,
        "words-next-status",
        "Next status",
        next_status,
    )))
}

fn swaps(t: Theme, action: &str) -> El {
    let plain = row()
        .gap(SPACE.xs)
        .center_y()
        .child(t.typeset(TextRole::Row, "Last action:").key("words-last"))
        .child(InlineSwap::new("words-action", action).build(t));
    let quiet = row()
        .center_y()
        .child(InlineSwap::new("words-note", action).role(TextRole::Description).tone(Tone::Success).trail(SPACE.xs).build(t))
        .child(t.typeset(TextRole::Description, "to the clipboard").key("words-note-tail"));
    let pieces = tiles(
        "words-swaps",
        vec![stage(t, "words-inline", "A word in a line", plain), stage(t, "words-quiet", "Quiet, in a tone, with a word after it", quiet)],
    );
    col().key("words-swap-demo").gap(SPACE.lg).child(pieces).child(row().key("words-swap-controls").child(next(
        t,
        "words-next-action",
        "Next action",
        next_action,
    )))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let (status, action) = current(s);
    page(
        t,
        "words",
        "Words",
        "A word that changes in place: the old one leaves before the new one arrives.",
        vec![
            section(t, "section-drum", "Drum: the new word rises while the old one leaves", drums(t, status)),
            section(t, "section-swap", "InlineSwap: the width glides and the letters dissolve", swaps(t, action)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a roll to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "words"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    /// The accessible name of the element keyed `key`.
    fn said(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    #[test]
    fn gallery_words_page_shows_its_first_words_at_rest_with_named_buttons() {
        let rt = opened();
        for key in ["words-status", "words-heading", "words-action", "words-note", "words-next-status", "words-next-action"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(said(&rt, "words-status").as_deref(), Some("Thinking"));
        assert_eq!(said(&rt, "words-heading").as_deref(), Some("Thinking"));
        assert_eq!(said(&rt, "words-action").as_deref(), Some("Copy"));
        assert_eq!(said(&rt, "words-note").as_deref(), Some("Copy"));
    }

    #[test]
    fn gallery_words_a_press_gives_each_piece_its_next_word_and_the_list_goes_round() {
        let mut rt = opened();
        for want in STATUSES.iter().cycle().skip(1).take(STATUSES.len()) {
            click(&mut rt, "words-next-status");
            settle(&mut rt);
            assert_eq!(said(&rt, "words-status").as_deref(), Some(*want));
            assert_eq!(said(&rt, "words-heading").as_deref(), Some(*want), "both drums follow the page's word");
        }
        assert_eq!(said(&rt, "words-action").as_deref(), Some("Copy"), "the other piece is its own");
        for want in ["Copy all", "Copied", "Copy"] {
            click(&mut rt, "words-next-action");
            settle(&mut rt);
            assert_eq!(said(&rt, "words-action").as_deref(), Some(want));
            assert_eq!(said(&rt, "words-note").as_deref(), Some(want));
        }
    }
}
