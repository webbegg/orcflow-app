use super::*;
use crate::card::log::CAPS;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};
use sleipnir_ui::elements::testing::{a11y, both, info, inside};

const FRAME: f64 = 1.0 / 60.0;
const WINDOW: (f32, f32) = (480.0, 360.0);
const WIDTH: f32 = 400.0;

/// What a test window holds: the console's inputs, and what its Copy buttons did.
struct Demo {
    t: Theme<'static>,
    command: Option<String>,
    output: String,
    running: bool,
    copied: [bool; 2],
    handled: bool,
    log: Vec<&'static str>,
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let mut console = Console::new("c", s.output.clone())
        .running(s.running)
        .copied_command(s.copied[0])
        .copied_output(s.copied[1])
        .reduced_motion(cx.is_reduced_motion());
    if let Some(command) = &s.command {
        console = console.command(command.clone());
    }
    if s.handled {
        console = console
            .on_copy_command(|s: &mut Demo, _: &mut Tx| {
                s.log.push("command");
                s.copied[0] = true;
            })
            .on_copy_output(|s: &mut Demo, _: &mut Tx| {
                s.log.push("output");
                s.copied[1] = true;
            });
    }
    col().items_start().child(col().w(WIDTH).child(console.build(s.t)))
}

fn demo(t: Theme<'static>, command: Option<&str>, output: &str) -> Demo {
    Demo { t, command: command.map(str::to_owned), output: output.to_owned(), running: false, copied: [false; 2], handled: true, log: Vec::new() }
}

fn mount_demo(state: Demo) -> Runtime<Demo> {
    let dark = state.t.dark();
    let mut rt = Runtime::new(state, view, WINDOW, Env::new(dark, 2.0));
    settle(&mut rt);
    rt
}

fn mount(t: Theme<'static>, command: Option<&str>, output: &str) -> Runtime<Demo> {
    mount_demo(demo(t, command, output))
}

/// Frames until nothing moves; how many it took.
fn settle(rt: &mut Runtime<Demo>) -> usize {
    rt.frame(0.0);
    (0..600).position(|_| !rt.frame(FRAME)).expect("it comes to rest")
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    settle(rt);
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn over(rt: &mut Runtime<Demo>, key: &str) {
    let r = info(rt, key).rect;
    rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    settle(rt);
}

fn press_on(rt: &mut Runtime<Demo>, key: &str) {
    over(rt, key);
    let r = info(rt, key).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn tab(rt: &mut Runtime<Demo>) {
    rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
    settle(rt);
}

fn lines(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
}

/// How far the output's end stands below the viewport's, in points: 0 when it shows its end.
fn below_end(rt: &Runtime<Demo>) -> f32 {
    let (view, out) = (info(rt, "c-scroll").rect, info(rt, "c-output").rect);
    (out[1] + out[3]) - (view[1] + view[3])
}

#[test]
fn chat_cards_console_is_a_group_named_by_its_command_with_a_group_per_section() {
    for t in both() {
        let rt = mount(t, Some("cargo test -q"), "ok");
        let card = a11y(&rt, "c").unwrap_or_default();
        assert_eq!((card["role"].as_str(), card["name"].as_str()), (Some("group"), Some("Console: cargo test -q")), "{card}");
        for (key, name) in [("c-command", "Command"), ("c-output", "Output")] {
            let node = a11y(&rt, key).unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("group"), Some(name)), "{node}");
        }
    }
    let rt = mount(both()[0], Some("  cargo   build\n  --release "), "ok");
    assert_eq!(a11y(&rt, "c").unwrap_or_default()["name"], "Console: cargo build --release", "a command reads as one line");
    let rt = mount(both()[0], None, "ok");
    assert_eq!(a11y(&rt, "c").unwrap_or_default()["name"], "Output", "without a command it is named by what it holds");
}

#[test]
fn chat_cards_console_stacks_the_command_on_the_base_layer_over_the_output_on_layer_1() {
    for t in both() {
        let rt = mount(t, Some("ls"), "a\nb");
        let (command, rule, output) = (info(&rt, "c-command"), info(&rt, "c-rule"), info(&rt, "c-output"));
        assert_eq!((command.fill, output.fill), (t.k.c.bg_base, t.k.c.layer_01));
        assert!(
            command.rect[1] + command.rect[3] <= rule.rect[1] + 0.01 && rule.rect[1] + rule.rect[3] <= output.rect[1] + 0.01,
            "command, rule, output"
        );
        assert_eq!((rule.rect[3], rule.fill), (t.hair, t.border_muted()), "a hairline between");
        let card = info(&rt, "c");
        assert_eq!((card.radius, card.border_color), (RADIUS.lg, Some(t.border_muted())));
        assert!(card.clips, "the sections take the card's corners");
        assert_eq!(card.rect[2], WIDTH);
        assert_eq!(inside(&rt, "c-command", "c-command-text").text_color, Some(t.text()));
        assert_eq!(inside(&rt, "c-output", "c-output-text").text_color, Some(t.muted()));
        assert_eq!(info(&rt, "c-output-text").text_style.map(|s| s.size), Some(t.font(TextRole::Code).size), "in the code face");
    }
}

#[test]
fn chat_cards_console_without_a_command_is_its_output_alone() {
    let rt = mount(both()[0], None, "a\nb");
    assert!(has(&rt, "c-output") && !has(&rt, "c-command") && !has(&rt, "c-rule") && !has(&rt, "c-command-copy"));
    let rt = mount(both()[0], Some("   "), "a");
    assert!(!has(&rt, "c-command"), "a blank command is none");
}

#[test]
fn chat_cards_console_shows_the_output_without_escapes_or_carriage_returns() {
    let rt = mount(both()[0], Some("cargo test"), "\u{1b}[1;32m   Compiling\u{1b}[0m x\r\n\u{1b}[31mfailed\u{1b}[0m\r\n");
    assert_eq!(info(&rt, "c-output-text").text.as_deref(), Some("   Compiling x\nfailed"), "no escapes, LF line ends, no empty last line");
    assert_eq!(info(&rt, "c-command-text").text.as_deref(), Some("cargo test"));
}

#[test]
fn chat_cards_console_a_long_output_shows_its_tail_and_says_how_much_was_cut() {
    let total = 1000;
    let rt = mount(both()[0], Some("yes"), &lines(total));
    let text = info(&rt, "c-output-text").text.unwrap_or_default();
    assert_eq!(text.lines().count(), CAPS.lines);
    assert!(text.ends_with("line 1000") && text.starts_with("line 801"), "{}", &text[..20]);
    let cut = info(&rt, "c-output-cut");
    assert_eq!(cut.text.as_deref(), Some("800 earlier lines not shown"));
    assert_eq!(cut.text_color, Some(both()[0].faint()));
    assert!(cut.rect[1] < info(&rt, "c-output-text").rect[1], "the line above the tail");
    let rt = mount(both()[0], Some("ls"), &lines(CAPS.lines));
    assert!(!has(&rt, "c-output-cut"), "nothing cut, nothing said");
    let rt = mount(both()[0], Some("ls"), &lines(CAPS.lines + 1));
    assert_eq!(info(&rt, "c-output-cut").text.as_deref(), Some("1 earlier line not shown"));
}

#[test]
fn chat_cards_console_one_huge_line_never_reaches_the_shaper_whole() {
    let rt = mount(both()[0], None, &"x".repeat(300_000));
    let text = info(&rt, "c-output-text").text.unwrap_or_default();
    assert!(text.len() <= CAPS.bytes + CAPS.bytes / CAPS.line + 1, "{}", text.len());
    assert!(text.split('\n').all(|l| l.len() <= CAPS.line));
}

#[test]
fn chat_cards_console_with_nothing_to_show_says_so_and_has_no_copy_for_it() {
    for t in both() {
        let mut rt = mount(t, Some("true"), "");
        assert_eq!(info(&rt, "c-output-empty").text.as_deref(), Some("No output"));
        assert_eq!(info(&rt, "c-output-empty").text_color, Some(t.faint()));
        assert!(!has(&rt, "c-output-text") && !has(&rt, "c-output-copy"), "nothing to copy");
        assert!(has(&rt, "c-command-copy"), "the command still copies");
        set(&mut rt, |s| s.running = true);
        assert_eq!(info(&rt, "c-output-empty").text.as_deref(), Some("Running"));
        set(&mut rt, |s| s.output = "\n".into());
        assert!(has(&rt, "c-output-empty"), "a lone line break is no output");
    }
}

#[test]
fn chat_cards_console_is_one_scroll_capped_at_its_height() {
    let mut rt = mount(both()[0], Some("yes"), &lines(300));
    let scroll = info(&rt, "c-scroll");
    assert_eq!((scroll.rect[3], scroll.scroll_axes), (CONSOLE_MAX_H, [false, true]));
    assert_eq!(
        rt.elements().iter().filter(|e| e.scroll_axes[1] && e.key.as_deref().is_some_and(|k| k.starts_with("c-"))).count(),
        1,
        "one scroll for both"
    );
    assert!(info(&rt, "c").rect[3] <= CONSOLE_MAX_H + 2.0 * both()[0].hair, "the card is as tall as the scroll and its ring");
    set(&mut rt, |s| s.output = "short".into());
    assert!(info(&rt, "c-scroll").rect[3] < CONSOLE_MAX_H, "a short output is as tall as it is");
}

#[test]
fn chat_cards_console_the_scroll_is_click_focusable_but_no_tab_stop() {
    let mut rt = mount(both()[0], Some("yes"), &lines(300));
    assert!(info(&rt, "c-scroll").focusable, "a click focuses it, so the scroll keys work");
    tab(&mut rt);
    assert!(info(&rt, "c-command-copy").focused && !info(&rt, "c-scroll").focused, "Tab goes to Copy, past the scroll");
}

#[test]
fn chat_cards_console_follows_its_end_while_running() {
    let mut rt = mount_demo(Demo { running: true, ..demo(both()[0], Some("yes"), &lines(60)) });
    assert!(below_end(&rt).abs() <= 1.0, "it starts on its end: {}", below_end(&rt));
    assert!(info(&rt, "c-output-text").scrolled[1] > 0.0, "scrolled down");
    for more in [100, 200] {
        set(&mut rt, |s| s.output = lines(more));
        assert!(below_end(&rt).abs() <= 1.0, "and holds it as output arrives: {}", below_end(&rt));
    }
}

#[test]
fn chat_cards_console_finished_it_stays_at_its_start() {
    let mut rt = mount(both()[0], Some("yes"), &lines(60));
    assert_eq!(info(&rt, "c-output-text").scrolled[1], 0.0, "at its start");
    set(&mut rt, |s| s.output = lines(120));
    assert_eq!(info(&rt, "c-output-text").scrolled[1], 0.0, "more output moves nothing");
    // A console that runs from here, with room to spare, follows what arrives.
    set(&mut rt, |s| (s.output, s.running) = (lines(5), true));
    set(&mut rt, |s| s.output = lines(180));
    assert!(info(&rt, "c-output-text").scrolled[1] > 0.0, "running, it follows");
}

#[test]
fn chat_cards_console_has_a_copy_per_section_named_for_it() {
    for t in both() {
        let mut rt = mount(t, Some("ls"), "a");
        let (command, output) = (info(&rt, "c-command-copy"), info(&rt, "c-output-copy"));
        assert_eq!((command.role, command.label.as_deref()), ("button", Some("Copy command")));
        assert_eq!((output.role, output.label.as_deref()), ("button", Some("Copy output")));
        assert!(command.focusable && output.focusable);
        assert!(inside(&rt, "c-command", "c-command-copy").rect[1] < inside(&rt, "c-output", "c-output-copy").rect[1], "one in each section");
        set(&mut rt, |s| s.copied = [true, false]);
        assert_eq!(info(&rt, "c-command-copy").label.as_deref(), Some("Copied"));
        assert_eq!(info(&rt, "c-output-copy").label.as_deref(), Some("Copy output"), "each section has its own check");
        set(&mut rt, |s| s.copied = [false, true]);
        assert_eq!(
            (info(&rt, "c-command-copy").label.as_deref(), info(&rt, "c-output-copy").label.as_deref()),
            (Some("Copy command"), Some("Copied"))
        );
    }
}

#[test]
fn chat_cards_console_copy_sits_at_the_ends_corner_of_its_section_in_any_direction() {
    let rt = mount(both()[0], Some("ls"), "a");
    for part in ["command", "output"] {
        let (section, copy) = (info(&rt, &format!("c-{part}")), info(&rt, &format!("c-{part}-copy-holder")));
        assert_eq!(copy.rect[0] + copy.rect[2], section.rect[0] + section.rect[2] - COPY_INSET, "{part}: the right, as a terminal reads");
        assert_eq!(copy.rect[1], section.rect[1] + COPY_INSET, "{part}: the top");
        let text = info(&rt, &format!("c-{part}-text"));
        assert!(text.rect[0] + text.rect[2] <= copy.rect[0], "{part}: its text leaves it room");
    }
}

#[test]
fn chat_cards_console_copy_shows_on_hover_or_focus_within_its_section_only() {
    for t in both() {
        let mut rt = mount(t, Some("ls"), "a");
        assert_eq!((info(&rt, "c-command-copy-holder").opacity, info(&rt, "c-output-copy-holder").opacity), (0.0, 0.0), "hidden at rest");
        over(&mut rt, "c-command-text");
        assert_eq!((info(&rt, "c-command-copy-holder").opacity, info(&rt, "c-output-copy-holder").opacity), (1.0, 0.0), "the hovered section's");
        over(&mut rt, "c-output-text");
        assert_eq!((info(&rt, "c-command-copy-holder").opacity, info(&rt, "c-output-copy-holder").opacity), (0.0, 1.0));
        rt.pointer_move(470.0, 350.0);
        settle(&mut rt);
        assert_eq!(info(&rt, "c-output-copy-holder").opacity, 0.0, "hidden when the pointer leaves");
        tab(&mut rt);
        assert!(info(&rt, "c-command-copy").focused);
        assert_eq!((info(&rt, "c-command-copy-holder").opacity, info(&rt, "c-output-copy-holder").opacity), (1.0, 0.0), "shown to keyboard focus");
        tab(&mut rt);
        assert!(info(&rt, "c-output-copy").focused);
        assert_eq!((info(&rt, "c-command-copy-holder").opacity, info(&rt, "c-output-copy-holder").opacity), (0.0, 1.0));
    }
}

#[test]
fn chat_cards_console_copy_puts_the_command_and_the_whole_output_on_the_clipboard() {
    let output = format!("\u{1b}[32m{}\u{1b}[0m\r\n", lines(500));
    for handled in [true, false] {
        let mut rt = mount_demo(Demo { handled, ..demo(both()[0], Some("cargo test"), &output) });
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        press_on(&mut rt, "c-command-copy");
        assert_eq!(board.text().as_deref().map(String::as_str), Some("cargo test"));
        press_on(&mut rt, "c-output-copy");
        let copied = board.text().unwrap_or_default();
        assert_eq!(copied.as_str(), format!("{}\n", lines(500)), "handled {handled}: cleaned, and not just the tail");
        assert_eq!(rt.state.log, if handled { vec!["command", "output"] } else { Vec::new() });
        assert_eq!(rt.state.copied, if handled { [true, true] } else { [false, false] });
    }
}

#[test]
fn chat_cards_console_copy_by_keyboard() {
    let mut rt = mount(both()[0], Some("ls"), "a");
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    tab(&mut rt);
    tab(&mut rt);
    assert!(info(&rt, "c-output-copy").focused);
    rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
    settle(&mut rt);
    assert_eq!(rt.state.log, ["output"]);
    assert_eq!(board.text().as_deref().map(String::as_str), Some("a"));
}

#[test]
fn chat_cards_console_a_multi_megabyte_output_builds_and_copy_still_copies_all_of_it() {
    let output = lines(400_000);
    assert!(output.len() > 3_000_000, "{}", output.len());
    let mut rt = mount(both()[0], Some("cat big.log"), &output);
    let shown = info(&rt, "c-output-text").text.unwrap_or_default();
    assert!(shown.len() <= CAPS.bytes + CAPS.bytes / CAPS.line + 1, "only the tail is drawn: {}", shown.len());
    assert!(shown.ends_with("line 400000"));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    press_on(&mut rt, "c-output-copy");
    let copied = board.text().unwrap_or_default();
    assert_eq!(copied.len(), output.len(), "all of it, not the tail");
    assert!(copied.as_str() == output, "and as it was");
}

#[test]
fn chat_cards_console_holds_its_output_for_copy_without_copying_it_per_build() {
    use std::rc::Rc;
    let t = both()[0];
    let output: Rc<str> = lines(50_000).into();
    for command in [None, Some("ls")] {
        let mut console = Console::new("c", Rc::clone(&output));
        if let Some(command) = command {
            console = console.command(command);
        }
        let built = console.build(t);
        assert_eq!(Rc::strong_count(&output), 2, "the built card shares the app's text for Copy: no copy of it was made");
        drop(built);
        assert_eq!(Rc::strong_count(&output), 1, "and lets go of it with the card");
    }
    // Text that has to be cleaned is copied, once, as the clean text.
    let dirty: Rc<str> = "a\r\nb".into();
    let built = Console::new("c", Rc::clone(&dirty)).build(t);
    assert_eq!(Rc::strong_count(&dirty), 1, "the card holds the cleaned text, not the raw");
    drop(built);
}

#[test]
fn chat_cards_console_a_huge_command_is_capped_like_the_output_and_copy_still_has_all_of_it() {
    let command = format!("echo {}", "z".repeat(300_000));
    let mut rt = mount(both()[0], Some(&command), "ok");
    let shown = info(&rt, "c-command-text").text.unwrap_or_default();
    assert!(shown.len() <= CAPS.bytes + CAPS.bytes / CAPS.line + 4, "{}", shown.len());
    assert!(shown.split('\n').all(|l| l.len() <= CAPS.line + 3), "no line reaches the shaper whole");
    assert!(shown.ends_with('…') && shown.starts_with("echo zzz"), "its start, and a mark that it goes on");
    let name = a11y(&rt, "c").and_then(|n| n.get("name").and_then(|n| n.as_str().map(str::to_owned))).unwrap_or_default();
    assert!(name.chars().count() <= "Console: ".len() + plain::LINE_MAX, "the name is capped: {}", name.chars().count());
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    press_on(&mut rt, "c-command-copy");
    assert_eq!(board.text().unwrap_or_default().as_str(), command, "Copy has the whole command");
}

#[test]
fn chat_cards_console_under_reduce_motion_copy_shows_at_once() {
    let frames = |reduced: bool| {
        let mut rt = mount(both()[0], Some("ls"), "a");
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let r = info(&rt, "c-command-text").rect;
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let n = settle(&mut rt);
        assert_eq!(info(&rt, "c-command-copy-holder").opacity, 1.0);
        n
    };
    let (moving, reduced) = (frames(false), frames(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");
}
