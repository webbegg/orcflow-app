use super::*;
use crate::DEF;
use rune::{ElementInfo, Key, Mods, Runtime};
use sleipnir_shell::testing::{click, press, runtime_for};
use sleipnir_shell::views;

/// Frames for the page to open and everything on it to rest.
const SETTLE: usize = 90;
const FRAME: f64 = 1.0 / 60.0;

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..SETTLE {
        rt.frame(FRAME);
    }
}

fn opened() -> Runtime<App> {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(|s, _| views::open(s, "terminal"));
    settle(&mut rt);
    rt
}

fn of(rt: &Runtime<App>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
}

fn page_state(rt: &Runtime<App>) -> &TerminalPage {
    rt.state.kernel.slots.try_get(&TERMINAL).expect("the live view filled the slot as it mounted")
}

#[test]
fn gallery_terminal_sample_is_a_test_run_in_the_history_then_a_showcase_and_a_prompt() {
    let t = Terminal::canned(&bytes(), COLS, ROWS);
    let s = t.snapshot();
    assert!(s.history > 0, "the run is above the screen, to scroll up to");
    assert_eq!(s.row_text(usize::from(s.rows) - 1), "$", "the prompt is the last row");
    assert_eq!((s.cursor.row, s.cursor.col), (s.rows - 1, 2), "and the cursor sits after it");
    let all = t.text_between(Pos { line: 0, col: 0 }, Pos { line: s.history + usize::from(s.rows) - 1, col: COLS });
    for text in [RESULT, "cargo test -p sleipnir-terminal", "日本語のテスト", "한국어", "🚀 ✅ 🎉", "e\u{301}", "underline", "all of it"]
    {
        assert!(all.contains(text), "{text} is in the sample");
    }
}

#[test]
fn gallery_terminal_opens_with_the_terminal_as_many_cells_as_its_sample_and_68_passed_selected() {
    let rt = opened();
    let st = page_state(&rt);
    let s = st.pane.snapshot();
    assert_eq!((s.cols, s.rows), (COLS, ROWS), "its host is exactly its cells");
    assert_eq!(st.pane.selected_text().as_deref(), Some(SELECTED), "the selection made at the start held");
    let screen = of(&rt, "term-screen");
    assert!(screen.focusable && screen.rect[2] > 400.0, "{:?}", screen.rect);
    assert!(of(&rt, "term-scrollbar-thumb").rect[3] > 0.0, "there is history to scroll in");
}

#[test]
fn gallery_terminal_what_the_keys_would_send_is_said_under_it() {
    let mut rt = opened();
    assert_eq!(of(&rt, "term-sent").text.as_deref(), Some(NOTHING));
    click(&mut rt, "term-screen");
    settle(&mut rt);
    for (key, said) in [(Key::Enter, "Last sent: CR"), (Key::Up, "Last sent: ESC [ A"), (Key::Text("ls".into()), "Last sent: l s")] {
        press(&mut rt, key, Mods::default());
        settle(&mut rt);
        assert_eq!(of(&rt, "term-sent").text.as_deref(), Some(said));
    }
    assert_eq!(page_state(&rt).pane.selected_text(), None, "typing cleared the selection");
}

#[test]
fn gallery_terminal_the_cursors_are_an_outline_a_block_a_bar_and_an_underline() {
    let rt = opened();
    let unfocused = of(&rt, "term-outline-cursor");
    assert!(unfocused.border_color.is_some() && unfocused.fill.a == 0.0, "an outline");
    let block = of(&rt, "term-block-cursor");
    assert!(block.border_color.is_none() && block.fill.a > 0.0, "a block");
    assert_eq!(of(&rt, "term-bar-cursor").rect[2], 2.0, "a bar");
    assert_eq!(of(&rt, "term-underline-cursor").rect[3], 2.0, "an underline");
}

#[test]
fn gallery_terminal_said_names_the_control_characters() {
    assert_eq!(said(b""), NOTHING);
    assert_eq!(said(b"\x1b[A"), "Last sent: ESC [ A");
    assert_eq!(said(b"\r\x7f\t\x03"), "Last sent: CR DEL TAB ^C");
    assert_eq!(said("é".as_bytes()), "Last sent: é");
}
