use super::*;
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};

/// The window's state: the theme, the chips the app holds, and the ids it was asked to drop.
struct Demo {
    t: Theme<'static>,
    items: Vec<Attachment>,
    removable: bool,
    asked: Vec<String>,
}

fn items() -> Vec<Attachment> {
    vec![Attachment::new("a", "design-notes.md", "Markdown"), Attachment::new("b", "a-very-long-screenshot-name-that-must-be-cut.png", "PNG")]
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let chips = AttachmentChips::new("chips", s.items.clone());
    let chips = if s.removable {
        chips.on_remove(|s: &mut Demo, id: &str, _: &mut Tx| {
            s.asked.push(id.to_owned());
            s.items.retain(|a| a.id != id);
        })
    } else {
        chips
    };
    col().items_start().w(480.0).child(chips.build(s.t))
}

fn mount(t: Theme<'static>, removable: bool) -> Runtime<Demo> {
    let mut rt = Runtime::new(Demo { t, items: items(), removable, asked: Vec::new() }, view, (480.0, 200.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

#[test]
fn chat_composer_chips_reading_order_runs_backwards_only_under_right_to_left() {
    assert_eq!(in_reading_order(false, vec!["a", "b", "c"]), ["a", "b", "c"]);
    assert_eq!(in_reading_order(true, vec!["a", "b", "c"]), ["c", "b", "a"]);
    assert!(in_reading_order::<u8>(true, Vec::new()).is_empty());
}

#[test]
fn chat_composer_chips_each_is_a_160_pt_card_with_the_name_over_the_kind() {
    for t in both() {
        let rt = mount(t, true);
        for id in ["a", "b"] {
            let chip = info(&rt, &format!("chips-chip-{id}"));
            assert_eq!(chip.rect[2], CHIP_W, "{id} is as wide as a card");
            let (name, kind) = (
                inside(&rt, &format!("chips-chip-{id}"), &format!("chips-chip-{id}-name")),
                inside(&rt, &format!("chips-chip-{id}"), &format!("chips-chip-{id}-kind")),
            );
            assert!(name.rect[1] + name.rect[3] <= kind.rect[1] + 0.5, "the name is over the kind: {:?} {:?}", name.rect, kind.rect);
            assert_eq!(name.rect[0], kind.rect[0], "both start at the same edge");
            assert!(name.rect[0] + name.rect[2] <= chip.rect[0] + chip.rect[2], "a long name is cut inside the card");
        }
        let first = info(&rt, "chips-chip-a");
        assert_eq!(inside(&rt, "chips-chip-a", "chips-chip-a-name").text.as_deref(), Some("design-notes.md"));
        assert_eq!(inside(&rt, "chips-chip-a", "chips-chip-a-kind").text.as_deref(), Some("Markdown"));
        assert!(info(&rt, "chips-chip-b").rect[0] > first.rect[0] + first.rect[2], "the second stands after the first");
    }
}

#[test]
fn chat_composer_chips_a_chip_is_one_group_named_by_its_file_and_its_words_are_hidden() {
    let rt = mount(both()[0], true);
    let chip = info(&rt, "chips-chip-a");
    assert_eq!((chip.role, chip.label.as_deref()), ("group", Some("design-notes.md")));
    assert!(a11y(&rt, "chips-chip-a-name").is_none() && a11y(&rt, "chips-chip-a-kind").is_none());
}

#[test]
fn chat_composer_chips_the_remove_button_is_named_for_its_file() {
    for t in both() {
        let rt = mount(t, true);
        for (id, name) in [("a", "design-notes.md"), ("b", "a-very-long-screenshot-name-that-must-be-cut.png")] {
            let b = info(&rt, &format!("chips-chip-{id}-remove"));
            let word = format!("Remove {name}");
            assert_eq!((b.role, b.label.as_deref(), b.help.as_deref()), ("button", Some(word.as_str()), Some(word.as_str())));
            assert!(b.focusable);
            assert_eq!((b.rect[2], b.rect[3]), (REMOVE_SIDE, REMOVE_SIDE));
            assert!(a11y(&rt, &format!("chips-chip-{id}-remove-icon")).is_none(), "the cross is decoration");
        }
    }
}

#[test]
fn chat_composer_chips_without_on_remove_the_chips_carry_no_button() {
    let rt = mount(both()[0], false);
    assert!(has(&rt, "chips-chip-a") && !has(&rt, "chips-chip-a-remove") && !has(&rt, "chips-chip-b-remove"));
}

#[test]
fn chat_composer_chips_a_click_on_remove_asks_for_that_id_only() {
    let mut rt = mount(both()[0], true);
    click(&mut rt, "chips-chip-b-remove");
    assert_eq!(rt.state.asked, ["b"]);
    assert!(has(&rt, "chips-chip-a") && !has(&rt, "chips-chip-b"), "the app dropped it");
}

#[test]
fn chat_composer_chips_the_keyboard_reaches_each_remove_button_and_presses_it() {
    let mut rt = mount(both()[0], true);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "chips-chip-a-remove").focused, "the first Tab stop is the first chip's");
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "chips-chip-b-remove").focused, "then the second's");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.asked, ["b"], "Space removes the focused chip, as it presses any button");
    let mut rt = mount(both()[1], true);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.asked, ["a"], "in the other theme, the first");
}

#[test]
fn chat_composer_chips_the_remove_button_shows_for_focus_and_hides_at_rest() {
    let mut rt = mount(both()[0], true);
    let rest = info(&rt, "chips-chip-a-remove").opacity;
    press(&mut rt, Key::Tab);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let focused = info(&rt, "chips-chip-a-remove").opacity;
    assert!(rest < focused && focused == 1.0, "hidden at rest ({rest}), shown while focused ({focused})");
    assert!(info(&rt, "chips-chip-b-remove").opacity < focused, "only the focused chip's button shows");
}
