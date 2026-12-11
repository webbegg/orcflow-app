use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside, states};

/// Frames of 1/60 s until nothing moves; how many it took. A "Waiting" line shimmers for as
/// long as it waits, so this holds the window under Reduce Motion, where it rests.
fn settle<S>(rt: &mut Runtime<S>) -> usize {
    rt.set_system_reduced_motion(true);
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).expect("it comes to rest")
}

/// Whether an element keyed `key` is on screen (not leaving).
fn has<S>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// One press of `key`, then a frame.
fn press<S>(rt: &mut Runtime<S>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

/// Shift+Tab, then a frame.
fn back<S>(rt: &mut Runtime<S>) {
    rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
    rt.frame(0.0);
}

/// What a test window holds: the theme, how the dock is built, and what its callbacks did.
struct Demo {
    t: Theme<'static>,
    rtl: bool,
    claimed: bool,
    /// An app that claims the request as it answers, as the docs say it should.
    claim_on_press: bool,
    message: String,
    args: Option<String>,
    patterns: Vec<String>,
    log: Vec<&'static str>,
    /// Escapes that reached the window around the dock (the app's own Escape: a Stop, a close).
    bubbled: usize,
}

/// What an app's callback does: note the answer and, if it claims on press, claim.
fn answered(s: &mut Demo, what: &'static str) {
    s.log.push(what);
    s.claimed |= s.claim_on_press;
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let dock = PermissionDock::new("pd", "bash")
        .message(s.message.clone())
        .args(s.args.clone())
        .patterns(s.patterns.clone())
        .claimed(s.claimed)
        .on_deny(|s: &mut Demo, _: &mut Tx| answered(s, "deny"))
        .on_always(|s: &mut Demo, _: &mut Tx| answered(s, "always"))
        .on_once(|s: &mut Demo, _: &mut Tx| answered(s, "once"));
    col()
        .items_start()
        .on_key(|s: &mut Demo, ev: &KeyEvent, _: &mut Tx| {
            s.bubbled += usize::from(ev.key == Key::Escape);
            false
        })
        .child(dock.build_in(s.t, s.rtl))
}

fn demo(t: Theme<'static>) -> Demo {
    Demo {
        t,
        rtl: false,
        claimed: false,
        claim_on_press: false,
        message: "Run `rm -rf build`".to_owned(),
        args: Some("rm -rf build".to_owned()),
        patterns: vec!["build/**".to_owned()],
        log: Vec::new(),
        bubbled: 0,
    }
}

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, (560.0, 640.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

/// The dock at rest, as the app first draws it.
fn mount(t: Theme<'static>) -> Runtime<Demo> {
    let mut rt = mount_with(demo(t));
    settle(&mut rt);
    rt
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    rt.frame(0.0);
}

fn name_of(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    a11y(rt, key).and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

fn x(rt: &Runtime<Demo>, key: &str) -> f32 {
    info(rt, key).rect[0]
}

fn right(rt: &Runtime<Demo>, key: &str) -> f32 {
    let r = info(rt, key).rect;
    r[0] + r[2]
}

#[test]
fn chat_dock_permission_decide_lets_a_press_through_only_while_unclaimed() {
    // (claimed, pressed, decided)
    let table = [
        (false, Decision::Deny, Some(Decision::Deny)),
        (false, Decision::Always, Some(Decision::Always)),
        (false, Decision::Once, Some(Decision::Once)),
        (true, Decision::Deny, None),
        (true, Decision::Always, None),
        (true, Decision::Once, None),
    ];
    for (claimed, pressed, decided) in table {
        assert_eq!(decide(claimed, pressed), decided, "claimed {claimed}, {pressed:?}");
    }
}

#[test]
fn chat_dock_permission_escape_is_deny_unless_claimed_and_no_other_key_decides() {
    // (key, claimed, decided)
    let table = [
        (Key::Escape, false, Some(Decision::Deny)),
        (Key::Escape, true, None),
        (Key::Enter, false, None),
        (Key::Tab, false, None),
        (Key::Text("y".into()), false, None),
        (Key::Command('d'), false, None),
    ];
    for (key, claimed, decided) in table {
        assert_eq!(key_decision(&key, claimed), decided, "{key:?}, claimed {claimed}");
    }
}

#[test]
fn chat_dock_permission_description_joins_the_tool_and_the_request_and_skips_what_is_empty() {
    // (tool, message, what a reader hears)
    let table = [
        ("bash", "Run `rm -rf build`", "bash. Run `rm -rf build`"),
        ("bash", "", "bash"),
        ("bash", "   \n", "bash"),
        ("", "Read secrets.env", "Read secrets.env"),
        ("  edit ", " Change src/lib.rs ", "edit. Change src/lib.rs"),
        ("", "", ""),
    ];
    for (tool, message, said) in table {
        assert_eq!(description(tool, message), said, "{tool:?} {message:?}");
    }
}

#[test]
fn chat_dock_permission_decisions_are_named_and_keyed_by_their_part() {
    assert_eq!(Decision::ALL, [Decision::Once, Decision::Always, Decision::Deny]);
    let parts: Vec<_> = Decision::ALL.iter().map(|d| d.part()).collect();
    assert_eq!(parts, ["once", "always", "deny"]);
}

#[test]
fn chat_dock_permission_is_a_dialog_named_by_its_title_with_the_request_in_its_face() {
    for t in both() {
        let rt = mount(t);
        let node = a11y(&rt, "pd-box").unwrap_or_default();
        assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("dialog"), Some("Permission required")), "{node}");
        let face = a11y(&rt, "pd-face").unwrap_or_default();
        assert_eq!(face["name"].as_str(), Some("bash. Run `rm -rf build`"), "{face}");
        for part in ["pd-mark", "pd-title", "pd-tool", "pd-message", "pd-args", "pd-patterns", "pd-footer"] {
            assert!(has(&rt, part), "{part} is drawn");
        }
        assert_eq!(info(&rt, "pd-title").text.as_deref(), Some("Permission required"));
        assert_eq!(info(&rt, "pd-tool").text.as_deref(), Some("bash"));
        assert_eq!(info(&rt, "pd-message").text.as_deref(), Some("Run `rm -rf build`"));
        assert_eq!(info(&rt, "pd-args-label").text.as_deref(), Some("Arguments"));
        assert_eq!(info(&rt, "pd-args-text").text.as_deref(), Some("rm -rf build"));
        assert_eq!(info(&rt, "pd-patterns-label").text.as_deref(), Some("Asks for"));
        assert_eq!(info(&rt, "pd-patterns-text").text.as_deref(), Some("build/**"));
        // What the dialog and the face name is said once.
        for hidden in ["pd-mark", "pd-title", "pd-tool", "pd-message"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is not read twice");
        }
    }
}

#[test]
fn chat_dock_permission_parts_without_content_are_not_drawn() {
    let mut state = demo(both()[0]);
    state.args = None;
    state.patterns = Vec::new();
    let mut rt = mount_with(state);
    settle(&mut rt);
    for part in ["pd-args", "pd-args-label", "pd-patterns", "pd-patterns-label"] {
        assert!(!has(&rt, part), "{part} has nothing to show");
    }
    set(&mut rt, |s| s.args = Some("  \n ".to_owned()));
    assert!(!has(&rt, "pd-args"), "blank arguments are none");
    assert!(has(&rt, "pd-deny") && has(&rt, "pd-always") && has(&rt, "pd-once"), "the answers stay");
}

#[test]
fn chat_dock_permission_buttons_are_named_by_their_action_and_are_buttons() {
    for t in both() {
        let rt = mount(t);
        for (key, name) in [("pd-deny", "Deny"), ("pd-always", "Allow always"), ("pd-once", "Allow once")] {
            let b = info(&rt, key);
            assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some(name), true), "{key}");
            assert_eq!(name_of(&rt, key).as_deref(), Some(name));
            assert!(!states(&rt, key).contains("disabled"), "{key} is live");
        }
    }
}

#[test]
fn chat_dock_permission_each_button_runs_its_own_callback() {
    let mut rt = mount(both()[0]);
    for key in ["pd-deny", "pd-always", "pd-once"] {
        click(&mut rt, key);
    }
    assert_eq!(rt.state.log, ["deny", "always", "once"]);
}

#[test]
fn chat_dock_permission_a_claimed_dock_disables_the_three_buttons_and_says_waiting() {
    for t in both() {
        let mut rt = mount(t);
        assert!(!has(&rt, "pd-waiting"), "nothing waits before a press");
        set(&mut rt, |s| s.claimed = true);
        settle(&mut rt);
        for key in ["pd-deny", "pd-always", "pd-once"] {
            let b = info(&rt, key);
            assert!(states(&rt, key).contains("disabled") && !b.focusable, "{key} is off and out of the Tab order: {b:?}");
            assert!(b.layer_opacity < 1.0, "{key} is dimmed");
            click(&mut rt, key);
        }
        assert!(rt.state.log.is_empty(), "a press while claimed does nothing: {:?}", rt.state.log);
        assert_eq!(inside(&rt, "pd-status", "pd-waiting").label.as_deref(), Some("Waiting"), "the line sits in the live region");
        set(&mut rt, |s| s.claimed = false);
        settle(&mut rt);
        assert!(!has(&rt, "pd-waiting"), "the line goes when the request is free again");
        click(&mut rt, "pd-once");
        assert_eq!(rt.state.log, ["once"], "the buttons are live again");
    }
}

#[test]
fn chat_dock_permission_the_waiting_line_is_one_polite_live_region_that_stays_mounted() {
    let mut rt = mount(both()[0]);
    let before = info(&rt, "pd-status");
    let node = a11y(&rt, "pd-status").unwrap_or_else(|| panic!("the live region is there before its words"));
    assert!(node.to_string().to_lowercase().contains("polite"), "{node}");
    set(&mut rt, |s| s.claimed = true);
    settle(&mut rt);
    let after = info(&rt, "pd-status");
    assert_eq!(before.path, after.path, "the same element: a reader hears a change, not an arrival");
    assert_eq!(name_of(&rt, "pd-waiting").as_deref(), Some("Waiting"));
}

#[test]
fn chat_dock_permission_deny_is_at_the_trailing_end_where_the_composers_stop_was_and_allow_once_is_the_primary() {
    for t in both() {
        let rt = mount(t);
        let (deny, always, once) = (x(&rt, "pd-deny"), x(&rt, "pd-always"), x(&rt, "pd-once"));
        assert!(once < always && always < deny, "Allow once, Allow always, Deny, left to right: {once} {always} {deny}");
        let gap = right(&rt, "pd-box") - right(&rt, "pd-deny");
        assert!(gap > 0.0 && gap <= FOOTER_PAD + 0.01, "Deny ends the row, one pad in from the box: {gap}");
        assert_ne!(info(&rt, "pd-once").fill, info(&rt, "pd-always").fill, "Allow once is the primary, the others neutral");
        assert_eq!(info(&rt, "pd-deny").fill, info(&rt, "pd-always").fill, "Deny and Allow always are both neutral");
    }
}

#[test]
fn chat_dock_permission_under_right_to_left_text_the_buttons_and_the_mark_mirror() {
    let mut state = demo(both()[0]);
    state.rtl = true;
    let mut rt = mount_with(state);
    settle(&mut rt);
    let (deny, always, once) = (x(&rt, "pd-deny"), x(&rt, "pd-always"), x(&rt, "pd-once"));
    assert!(deny < always && always < once, "Deny ends the row at the left: {deny} {always} {once}");
    let gap = x(&rt, "pd-deny") - x(&rt, "pd-box");
    assert!(gap > 0.0 && gap <= FOOTER_PAD + 0.01, "Deny is one pad in from the left edge: {gap}");
    assert!(x(&rt, "pd-mark") > x(&rt, "pd-title"), "the mark begins the line, at the right");
    // The reading order, so Tab goes Allow once, Allow always, Deny in either direction.
    assert_eq!(visual_order(false), [Decision::Once, Decision::Always, Decision::Deny]);
    assert_eq!(visual_order(true), [Decision::Deny, Decision::Always, Decision::Once]);
}

#[test]
fn chat_dock_permission_focus_goes_to_the_dock_not_an_answer_so_a_stray_enter_allows_nothing() {
    for t in both() {
        let mut rt = mount(t);
        assert!(info(&rt, "pd-face").focused, "the dock has focus as it appears");
        assert!(["pd-deny", "pd-always", "pd-once"].iter().all(|k| !info(&rt, k).focused), "no answer has it");
        assert_eq!(PermissionDock::face_key("pd"), "pd-face", "the key an app that moves focus itself asks for");
        // The Enter that sent the message, still held or typed as the dock replaced the composer.
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Text(" ".into()));
        assert!(rt.state.log.is_empty(), "a key meant for the composer answers nothing: {:?}", rt.state.log);
        press(&mut rt, Key::Tab);
        assert!(info(&rt, "pd-once").focused, "Tab enters at the first answer, Allow once");
    }
}

#[test]
fn chat_dock_permission_a_claimed_dock_takes_no_focus() {
    let mut state = demo(both()[0]);
    state.claimed = true;
    let mut rt = mount_with(state);
    settle(&mut rt);
    assert!(["pd-deny", "pd-always", "pd-once"].iter().all(|k| !info(&rt, k).focused), "a dock that waits has nothing to press");
}

#[test]
fn chat_dock_permission_tab_walks_allow_once_allow_always_deny_and_wraps_within_the_dock() {
    let mut rt = mount(both()[0]);
    for _ in 0..3 {
        press(&mut rt, Key::Tab);
    }
    assert!(info(&rt, "pd-deny").focused);
    back(&mut rt);
    assert!(info(&rt, "pd-always").focused, "Shift+Tab from Deny is Allow always");
    back(&mut rt);
    assert!(info(&rt, "pd-once").focused, "and then Allow once");
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "pd-always").focused, "Tab goes the other way");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["always"]);
}

#[test]
fn chat_dock_permission_escape_in_the_dock_is_deny() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["deny"], "Escape in the focused dock denies");
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["deny", "deny"], "from any button in the dock");
}

#[test]
fn chat_dock_permission_escape_while_claimed_does_nothing() {
    let mut rt = mount(both()[0]);
    set(&mut rt, |s| s.claimed = true);
    settle(&mut rt);
    click(&mut rt, "pd-title");
    press(&mut rt, Key::Escape);
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn chat_dock_permission_a_huge_argument_and_pattern_reach_the_shaper_capped() {
    let mut state = demo(both()[0]);
    state.args = Some("x".repeat(4 * 1024 * 1024));
    state.patterns = (0..4).map(|_| "p".repeat(4 * 1024 * 1024)).collect();
    let rt = mount_with(state);
    let cap = 2 * log::CAPS.bytes;
    let args = info(&rt, "pd-args-text").text.unwrap_or_default();
    assert!(args.len() <= cap && args.ends_with('…'), "the arguments keep their start: {} bytes", args.len());
    let patterns = info(&rt, "pd-patterns-text").text.unwrap_or_default();
    assert!(patterns.len() <= cap, "the patterns are cut as a whole: {} bytes", patterns.len());
}

#[test]
fn chat_dock_permission_a_pattern_is_one_line_and_a_long_tool_name_and_message_are_cut() {
    let mut state = demo(both()[0]);
    state.patterns = vec!["a/**\nb/**".to_owned(), "c   d".to_owned()];
    let rt = mount_with(state);
    assert_eq!(info(&rt, "pd-patterns-text").text.as_deref(), Some("a/** b/**\nc d"), "a pattern is one line, the list one line each");
    assert_eq!(one_line_max(&"y".repeat(LINE_MAX * 2), LINE_MAX).chars().count(), LINE_MAX);
    let dock = PermissionDock::new("long", "t".repeat(LINE_MAX * 4)).message("m".repeat(LINE_MAX * 4));
    assert!(dock.said().chars().count() <= 2 * LINE_MAX + ". ".len(), "what a reader hears is capped too");
}

#[test]
fn chat_dock_permission_under_reduce_motion_the_waiting_line_rests_and_the_dock_settles_at_once() {
    let moving = |reduced: bool| {
        let mut state = demo(both()[0]);
        state.claimed = true;
        let mut rt = mount_with(state);
        rt.set_system_reduced_motion(reduced);
        (0..120).map(|_| rt.frame(1.0 / 60.0)).filter(|&drew| drew).count()
    };
    let (shimmering, resting) = (moving(false), moving(true));
    assert_eq!(shimmering, 120, "the Waiting line sweeps for as long as it waits");
    assert!(resting < 30, "under Reduce Motion it comes to rest: {resting} frames of 120");
}

#[test]
fn chat_dock_permission_the_waiting_line_is_the_only_moving_part_and_only_while_claimed() {
    let mut rt = mount(both()[0]);
    assert!((0..30).all(|_| !rt.frame(1.0 / 60.0)), "an unclaimed dock at rest draws nothing that moves");
    assert!(!has(&rt, "sheen"));
    set(&mut rt, |s| s.claimed = true);
    assert!(has(&rt, "sheen"), "a claimed dock shimmers its Waiting");
}

/// The centre of the element keyed `key`.
fn centre<S>(rt: &Runtime<S>, key: &str) -> (f32, f32) {
    let r = info(rt, key).rect;
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

/// A click at `at` with no frame after it, as two land in one frame.
fn tap<S: 'static>(rt: &mut Runtime<S>, at: (f32, f32)) {
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
}

/// A window with a busy composer, then the dock swapped in at the same place.
struct Swap {
    t: Theme<'static>,
    edit: rune::TextEdit,
    docked: bool,
    log: Vec<&'static str>,
}

fn swap_view(s: &Swap, _: &mut Cx<Swap>) -> El {
    let body = if s.docked {
        PermissionDock::new("ask", "bash")
            .message("Run `rm -rf build`")
            .on_deny(|s: &mut Swap, _: &mut Tx| s.log.push("deny"))
            .on_always(|s: &mut Swap, _: &mut Tx| s.log.push("always"))
            .on_once(|s: &mut Swap, _: &mut Tx| s.log.push("once"))
            .build_in(s.t, false)
    } else {
        crate::composer::Composer::new("c", &s.edit)
            .on_edit(|s: &mut Swap| &mut s.edit)
            .on_submit(|s: &mut Swap, _: &mut Tx| s.log.push("send"))
            .busy(true)
            .on_stop(|s: &mut Swap, _: &mut Tx| s.log.push("stop"))
            .build(s.t)
    };
    col().key("window").w_full().h_full().justify_end().child(body)
}

#[test]
fn chat_dock_permission_a_click_aimed_at_the_composers_stop_as_it_arrives_denies() {
    for t in both() {
        let mut rt = Runtime::new(
            Swap { t, edit: rune::TextEdit::new(""), docked: false, log: Vec::new() },
            swap_view,
            (560.0, 640.0),
            Env::new(t.dark(), 2.0),
        );
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        let stop = centre(&rt, "c-submit");
        // The request arrives as the user's click on Stop lands: the dock's first frame, and a few after.
        rt.update(|s, _| s.docked = true);
        rt.frame(0.0);
        tap(&mut rt, stop);
        rt.frame(1.0 / 60.0);
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert!(!rt.state.log.contains(&"once") && !rt.state.log.contains(&"always"), "a click aimed at Stop never allows: {:?}", rt.state.log);
        // The same click while the dock is up and settled is on the button Stop's place became.
        let deny = info(&rt, "ask-deny").rect;
        assert!(deny[0] <= stop.0 && stop.0 <= deny[0] + deny[2], "Deny is where Stop was: {deny:?} vs {stop:?}");
    }
}

#[test]
fn chat_dock_permission_one_answer_per_build() {
    // (claims on press, what is pressed in one frame, then what ran)
    for claim in [true, false] {
        for second in ["pd-once", "pd-deny", "pd-always"] {
            let mut state = demo(both()[0]);
            state.claim_on_press = claim;
            let mut rt = mount_with(state);
            settle(&mut rt);
            let (first, then) = (centre(&rt, "pd-once"), centre(&rt, second));
            tap(&mut rt, first);
            tap(&mut rt, then);
            rt.frame(0.0);
            assert_eq!(rt.state.log, ["once"], "claim {claim}, Allow once then {second} in one frame");
        }
        let mut state = demo(both()[0]);
        state.claim_on_press = claim;
        let mut rt = mount_with(state);
        settle(&mut rt);
        let once = centre(&rt, "pd-once");
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        tap(&mut rt, once);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["deny"], "claim {claim}, Escape then a press in one frame");
    }
}

#[test]
fn chat_dock_permission_a_new_request_under_the_same_key_allows_nothing_on_enter() {
    let mut rt = mount(both()[0]);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "pd-once").focused);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["once"]);
    assert!(info(&rt, "pd-face").focused && !info(&rt, "pd-once").focused, "after an answer focus is back on the face");
    // The app shows the next request under the same key, without a claim.
    set(&mut rt, |s| s.message = "Run `ls`".to_owned());
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["once"], "an Enter nobody aimed at an answer allows nothing");
    // Escape answers too, and leaves focus on the face just the same.
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["once", "deny"]);
    assert!(info(&rt, "pd-face").focused, "after Escape focus is on the face too");
}

#[test]
fn chat_dock_permission_a_held_key_answers_nothing_the_first_press_answers_once() {
    let held = |key: Key| KeyEvent { key, mods: Mods::default() };
    let mut rt = mount(both()[0]);
    // A held Escape on the face: only repeats.
    rt.repeat_key(held(Key::Escape));
    rt.repeat_key(held(Key::Escape));
    rt.frame(0.0);
    assert!(rt.state.log.is_empty(), "a held Escape is not a Deny: {:?}", rt.state.log);
    assert_eq!(rt.state.bubbled, 0, "nor the app's Escape: the dock takes it");
    // A held Enter on a focused answer.
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "pd-once").focused);
    rt.repeat_key(held(Key::Enter));
    rt.repeat_key(held(Key::Enter));
    rt.frame(0.0);
    assert!(rt.state.log.is_empty(), "a held Enter is not a press: {:?}", rt.state.log);
    // Then a real Enter answers once, though its repeats follow it.
    press(&mut rt, Key::Enter);
    rt.repeat_key(held(Key::Enter));
    rt.repeat_key(held(Key::Escape));
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["once"]);
}
