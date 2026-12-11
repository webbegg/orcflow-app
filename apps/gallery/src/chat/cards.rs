//! Console & files.
//!
//! What a command printed and which files a turn changed. A finished [`Console`] of a test run
//! (its output has ANSI colour codes and CRLF line ends, which the console cleans; its two Copy
//! buttons show on hover or Tab and put the text on the clipboard, then show Copied), a
//! [`FileChanges`] card of three files with the first open on its diff
//! ([`diff_view`], one file, its own header left out: the row is the header), and a [`TurnDiff`]
//! of seven files shut past five, whose link shows the rest.
//!
//! The state sits in a kernel slot (`CARDS`) that fills on first use, a press or the first
//! frame of an open diff (its view asks for its `DiffState` to write to): until then the page
//! draws its start values. Nothing times Copied out (an app clears it after about a second and a
//! half; here Reset does), so a still of the page, its golden, shows everything at rest: Copy
//! hidden, one diff open, the turn's files shut.

use std::cell::Cell;

use rune::{Cx, El, Tx, col};
use sleipnir_chat::card::{Console, FileChanges, FileRow, TurnDiff};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::content::diff::{DiffState, FileDiff, FileStatus, diff_view};
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The cards' width.
const CARD_W: f32 = 560.0;
/// The command the console ran.
const COMMAND: &str = "cargo test -q -p sleipnir-chat chat_cards";
/// What it printed: colour codes, and the CRLF line ends of a terminal.
const OUTPUT: &str = "\u{1b}[1m\u{1b}[32m   Compiling\u{1b}[0m sleipnir-chat v0.1.0 (crates/sleipnir-chat)\r\n\
\u{1b}[1m\u{1b}[32m    Finished\u{1b}[0m `test` profile in 4.21s\r\n\
running 4 tests\r\n\
test card::log::tail ... \u{1b}[32mok\u{1b}[0m\r\n\
test card::plain::strip_ansi ... \u{1b}[32mok\u{1b}[0m\r\n\
test card::console::scroll ... \u{1b}[32mok\u{1b}[0m\r\n\
test card::files::rows ... \u{1b}[32mok\u{1b}[0m\r\n\
test result: \u{1b}[32mok\u{1b}[0m. 4 passed; 0 failed; 0 ignored\r\n";

/// The three files the card lists: one modified, one added, one deleted.
const OLD_CONSOLE: &str = "pub const CONSOLE_MAX_H: f32 = 200.0;\nconst PAD_Y: f32 = 10.0;\n\nfn build() {}\n";
const NEW_CONSOLE: &str = "pub const CONSOLE_MAX_H: f32 = 240.0;\nconst PAD_Y: f32 = SPACE.sm;\nconst COPY_INSET: f32 = SPACE.xs;\n\nfn build() {}\n";
const NEW_FILES: &str = "//! FileChanges.\n\npub const DIFF_H: f32 = 240.0;\n";
const OLD_NOTES: &str = "# Notes\n\nThe diff column is not ported.\n";

/// The turn's seven files, as a turn diff lists them: path, status, lines added and removed.
const TURN: [(&str, FileStatus, usize, usize); 7] = [
    ("crates/sleipnir-chat/src/card/console.rs", FileStatus::Added, 248, 0),
    ("crates/sleipnir-chat/src/card/files.rs", FileStatus::Added, 188, 0),
    ("crates/sleipnir-chat/src/card/log.rs", FileStatus::Added, 142, 0),
    ("crates/sleipnir-chat/src/card/mod.rs", FileStatus::Modified, 14, 1),
    ("crates/sleipnir-i18n/locales/app/en.json", FileStatus::Modified, 17, 0),
    ("apps/gallery/src/chat/cards.rs", FileStatus::Modified, 120, 9),
    ("docs/chat-notes.md", FileStatus::Deleted, 0, 31),
];

/// The page's state: which of the console's Copy buttons show Copied, the three files' diffs and
/// which are open, and whether the turn's diff lists every file.
pub struct CardsState {
    copied: [bool; 2],
    diffs: Vec<DiffState>,
    open: Vec<bool>,
    show_all: bool,
}

impl Default for CardsState {
    fn default() -> Self {
        let files = [
            FileDiff::from_texts("crates/sleipnir-chat/src/card/console.rs", OLD_CONSOLE, NEW_CONSOLE),
            FileDiff::between(None, Some("crates/sleipnir-chat/src/card/files.rs".into()), "", NEW_FILES),
            FileDiff::between(Some("docs/chat-notes.md".into()), None, OLD_NOTES, ""),
        ];
        let open = vec![true, false, false];
        Self { copied: [false; 2], diffs: files.into_iter().map(|f| DiffState::new(vec![f])).collect(), open, show_all: false }
    }
}

/// The page's state, put in the kernel's slots by the first press.
static CARDS: Slot<CardsState> = Slot::new();

thread_local! {
    /// The start values, for the frames before the first press has filled the slot. The views'
    /// diff getters return a reference, so they need something to point at: this is made once
    /// per thread and kept.
    static START: Cell<Option<&'static CardsState>> = const { Cell::new(None) };
}

fn start() -> &'static CardsState {
    START.with(|cell| match cell.get() {
        Some(state) => state,
        None => {
            let state: &'static CardsState = Box::leak(Box::default());
            cell.set(Some(state));
            state
        }
    })
}

/// The page's state: the slot's, or the start values until a press fills it.
fn state(s: &App) -> &CardsState {
    s.kernel.slots.try_get(&CARDS).unwrap_or_else(|| start())
}

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut CardsState)) {
    f(s.kernel.slots.get_or_default(&CARDS));
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut CardsState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

/// A card under its caption, at the page's card width.
fn captioned(t: Theme, key: &str, caption: &str, card: El) -> El {
    col().key(key.to_owned()).w(CARD_W).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(card)
}

fn console(t: Theme, st: &CardsState, reduced: bool) -> El {
    let console = Console::new("cards-console", OUTPUT)
        .command(COMMAND)
        .copied_command(st.copied[0])
        .copied_output(st.copied[1])
        .on_copy_command(|s: &mut App, _: &mut Tx| with_state(s, |c| c.copied[0] = true))
        .on_copy_output(|s: &mut App, _: &mut Tx| with_state(s, |c| c.copied[1] = true))
        .reduced_motion(reduced)
        .build(t);
    let reset = control(t, "cards-reset", "Reset", |c| *c = CardsState::default());
    col().key("cards-console-demo").w(CARD_W).gap(SPACE.md).child(console).child(reset)
}

/// The three files' diffs are kept apart: a view each, keyed `cards-diff-<i>`.
fn files(s: &App, t: Theme) -> El {
    let st = state(s);
    let rows = st
        .diffs
        .iter()
        .enumerate()
        .filter_map(|(i, diff)| diff.files().first().map(|file| (i, file)))
        .map(|(i, file)| {
            let row = FileRow::new(file.path(), FileStatus::from_kit(file.status)).lines(file.additions(), file.deletions());
            if !st.open[i] {
                return row;
            }
            let view = diff_view(
                t,
                format!("cards-diff-{i}"),
                move |s: &App| &state(s).diffs[i],
                move |s: &mut App| &mut s.kernel.slots.get_or_default(&CARDS).diffs[i],
            );
            // The row is the header: the view's own, one for its single file, is left out.
            row.diff(view.header_height(0.0).build(s, t.k))
        })
        .collect();
    FileChanges::new("cards-files", rows).on_toggle(|s: &mut App, i, _| with_state(s, |c| c.open[i] = !c.open[i])).build(t)
}

fn turn(t: Theme, st: &CardsState) -> El {
    let rows = TURN.iter().map(|&(path, status, added, removed)| FileRow::new(path, status).lines(added, removed)).collect();
    TurnDiff::new("cards-turn", rows)
        .show_all(st.show_all)
        .on_show_all(|s: &mut App, _: &mut Tx| with_state(s, |c| c.show_all = !c.show_all))
        .build(t)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let st = state(s);
    page(
        t,
        "chat-cards",
        "Console & files",
        "What a command printed and which files a turn changed.",
        vec![
            section(
                t,
                "section-console",
                "Console: ANSI colours and CRLF cleaned, Copy on hover or Tab for each section",
                captioned(t, "cards-console-box", "A finished command: its text over what it printed", console(t, st, cx.is_reduced_motion())),
            ),
            section(
                t,
                "section-files",
                "Changed files: press a row to open its diff",
                captioned(t, "cards-files-box", "Modified, added, deleted: the first is open", files(s, t)),
            ),
            section(
                t,
                "section-turn",
                "Turn diff: five files show until Show all",
                captioned(t, "cards-turn-box", "Seven changed files, shut past five", turn(t, st)),
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{ElementInfo, Key, KeyEvent, Mods, Runtime};
    use sleipnir_chat::card::DIFF_H;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a fade to rest.
    const SETTLE: usize = 60;
    const FRAME: f64 = 1.0 / 60.0;
    /// The gallery's window height (`sleipnir.json`).
    const WINDOW_H: f32 = 760.0;
    /// One wheel turn of `reveal`.
    const SCROLL_STEP: f32 = 200.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-cards"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn of(rt: &Runtime<App>, key: &str) -> ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
    }

    /// Scrolls the page until `key` is inside the window, then settles.
    fn reveal(rt: &mut Runtime<App>, key: &str) {
        let h = WINDOW_H;
        for _ in 0..40 {
            let r = of(rt, key).rect;
            if r[1] + r[3] <= h - 8.0 && r[1] >= 0.0 {
                break;
            }
            // A negative turn scrolls the page down.
            rt.wheel(r[0] + 1.0, h / 2.0, -SCROLL_STEP);
            settle(rt);
        }
    }

    fn press(rt: &mut Runtime<App>, key: &str) {
        reveal(rt, key);
        click(rt, key);
        settle(rt);
    }

    fn rows(rt: &Runtime<App>, card: &str) -> usize {
        (0..8).filter(|i| shown(rt, &format!("{card}-file-{i}"))).count()
    }

    #[test]
    fn gallery_chat_cards_shows_a_console_a_file_card_and_a_turn_diff_at_rest() {
        let rt = opened();
        for key in [
            "cards-console",
            "cards-console-command-text",
            "cards-console-output-text",
            "cards-files",
            "cards-files-file-0",
            "cards-files-diff-0",
            "cards-turn",
            "cards-turn-title",
            "cards-turn-all",
            "cards-reset",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        let at_rest = state(&rt.state);
        assert_eq!((at_rest.copied, at_rest.open.clone(), at_rest.show_all), ([false; 2], vec![true, false, false], false), "the start values");
    }

    #[test]
    fn gallery_chat_cards_the_console_is_finished_and_its_output_has_no_colour_codes() {
        let rt = opened();
        let group = rt.accessibility_json().to_string();
        assert!(group.contains("Console: cargo test -q -p sleipnir-chat chat_cards"), "the console is named by its command");
        let text = of(&rt, "cards-console-output-text").text.unwrap_or_default();
        assert!(!text.contains('\u{1b}') && !text.contains('\r'), "{text:?}");
        assert!(text.starts_with("   Compiling sleipnir-chat v0.1.0") && text.ends_with("4 passed; 0 failed; 0 ignored"), "{text:?}");
        assert_eq!(of(&rt, "cards-console-command-text").text.as_deref(), Some(COMMAND));
        assert!(!shown(&rt, "cards-console-output-cut"), "all of it shows");
        assert_eq!(of(&rt, "cards-console-scroll").scroll_axes, [false, true]);
    }

    #[test]
    fn gallery_chat_cards_copy_is_hidden_at_rest_and_shows_on_hover() {
        let mut rt = opened();
        assert_eq!(of(&rt, "cards-console-command-copy-holder").opacity, 0.0, "hidden at rest");
        assert_eq!(of(&rt, "cards-console-output-copy-holder").opacity, 0.0);
        let r = of(&rt, "cards-console-output-text").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert_eq!(of(&rt, "cards-console-output-copy-holder").opacity, 1.0, "shown under the pointer");
        assert_eq!(of(&rt, "cards-console-command-copy-holder").opacity, 0.0, "in its own section only");
    }

    #[test]
    fn gallery_chat_cards_copy_puts_the_text_on_the_clipboard_and_shows_copied_until_reset() {
        let mut rt = opened();
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        let r = of(&rt, "cards-console-command-text").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        click(&mut rt, "cards-console-command-copy");
        settle(&mut rt);
        assert_eq!(board.text().as_deref().map(String::as_str), Some(COMMAND));
        assert_eq!(of(&rt, "cards-console-command-copy").label.as_deref(), Some("Copied"));
        assert_eq!(of(&rt, "cards-console-output-copy").label.as_deref(), Some("Copy output"));
        press(&mut rt, "cards-reset");
        assert_eq!(of(&rt, "cards-console-command-copy").label.as_deref(), Some("Copy command"), "reset puts it back");
    }

    #[test]
    fn gallery_chat_cards_the_file_card_opens_its_first_file_on_a_diff_and_the_others_shut() {
        let rt = opened();
        assert_eq!(rows(&rt, "cards-files"), 3);
        assert_eq!(of(&rt, "cards-files-file-0").expanded, Some(true));
        assert_eq!((of(&rt, "cards-files-file-1").expanded, of(&rt, "cards-files-file-2").expanded), (Some(false), Some(false)));
        assert!(!shown(&rt, "cards-files-diff-1") && !shown(&rt, "cards-files-diff-2"));
        assert!(!shown(&rt, "cards-diff-0-file-0"), "the diff's own header is left out: the row is the header");
        let (bx, view) = (of(&rt, "cards-files-diff-0").rect, of(&rt, "cards-diff-0").rect);
        assert!(bx[3] < DIFF_H, "a short diff's box fits it: {bx:?}");
        assert!((bx[1] + bx[3] - (view[1] + view[3])).abs() < 0.5, "the view ends where its box does: {view:?} in {bx:?}");
        let words = rt
            .elements()
            .into_iter()
            .filter(|e| e.path.starts_with(&of(&rt, "cards-diff-0").path))
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(words.contains("240.0") && words.contains("COPY_INSET"), "the diff's lines are drawn: {words:?}");
    }

    #[test]
    fn gallery_chat_cards_pressing_a_row_opens_and_shuts_its_diff() {
        let mut rt = opened();
        press(&mut rt, "cards-files-file-1");
        assert_eq!(of(&rt, "cards-files-file-1").expanded, Some(true));
        assert!(shown(&rt, "cards-files-diff-1") && shown(&rt, "cards-files-diff-0"), "both open");
        press(&mut rt, "cards-files-file-0");
        assert!(!shown(&rt, "cards-files-diff-0") && shown(&rt, "cards-files-diff-1"));
        assert_eq!(of(&rt, "cards-files-file-0").expanded, Some(false));
        press(&mut rt, "cards-reset");
        assert!(shown(&rt, "cards-files-diff-0") && !shown(&rt, "cards-files-diff-1"), "reset puts the start back");
    }

    #[test]
    fn gallery_chat_cards_the_file_rows_toggle_from_the_keyboard() {
        let mut rt = opened();
        reveal(&mut rt, "cards-files-file-2");
        let r = of(&rt, "cards-files-file-2").rect;
        rt.pointer_down(r[0] + 40.0, r[1] + r[3] / 2.0);
        rt.pointer_up(r[0] + 40.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert!(shown(&rt, "cards-files-diff-2"));
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        settle(&mut rt);
        assert!(!shown(&rt, "cards-files-diff-2"), "Space on the focused row shuts it again");
    }

    #[test]
    fn gallery_chat_cards_the_turn_diff_is_seven_files_shut_past_five() {
        let rt = opened();
        assert_eq!(of(&rt, "cards-turn-title").text.as_deref(), Some("7 changed files"));
        assert_eq!(rows(&rt, "cards-turn-files"), 5);
        assert!(!shown(&rt, "cards-turn-files-file-5"));
        assert_eq!(of(&rt, "cards-turn-all").label.as_deref(), Some("Show all 7"));
        // 248 + 188 + 142 + 14 + 17 + 120 lines added, 1 + 9 + 31 removed: over all seven files.
        let want_added = TURN.iter().map(|f| f.2).sum::<usize>();
        assert_eq!(of(&rt, "cards-turn-stat-added").text.as_deref(), Some(format!("+{want_added}").as_str()));
        assert_eq!(of(&rt, "cards-turn-files-file-0").role, "group", "its rows show, they do not open");
    }

    #[test]
    fn gallery_chat_cards_show_all_lists_the_rest_and_show_less_puts_it_back() {
        let mut rt = opened();
        press(&mut rt, "cards-turn-all");
        assert_eq!(rows(&rt, "cards-turn-files"), 7);
        assert_eq!(of(&rt, "cards-turn-all").label.as_deref(), Some("Show less"));
        press(&mut rt, "cards-turn-all");
        assert_eq!(rows(&rt, "cards-turn-files"), 5);
        press(&mut rt, "cards-turn-all");
        press(&mut rt, "cards-reset");
        assert_eq!(rows(&rt, "cards-turn-files"), 5, "reset shuts it");
    }

    #[test]
    fn gallery_chat_cards_the_start_values_are_what_a_reset_state_draws() {
        let st = CardsState::default();
        assert_eq!((st.copied, st.open.clone(), st.show_all), ([false, false], vec![true, false, false], false));
        assert_eq!(st.diffs.len(), 3);
        assert_eq!(
            st.diffs.iter().filter_map(|d| d.files().first().map(|f| FileStatus::from_kit(f.status))).collect::<Vec<_>>(),
            [FileStatus::Modified, FileStatus::Added, FileStatus::Deleted]
        );
        assert!(std::ptr::eq(start(), start()), "one start state per thread");
    }
}
