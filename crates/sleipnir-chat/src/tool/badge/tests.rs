use super::*;
use sleipnir_ui::elements::testing::{a11y, both, info, inside, mount};

fn badge(t: Theme<'static>) -> El {
    RepeatBadge::new("badge", 12).build(t)
}

#[test]
fn chat_tool_repeat_text_is_a_times_sign_and_the_count() {
    assert_eq!(repeat_text(2), "×2");
    assert_eq!(repeat_text(12), "×12");
}

#[test]
fn chat_tool_repeat_badge_is_one_status_named_by_its_count() {
    for t in both() {
        let rt = mount(t, badge);
        let b = info(&rt, "badge");
        assert_eq!((b.role, b.label.as_deref()), ("status", Some("Repeated 12 times")));
        assert!(a11y(&rt, "badge-text").is_none(), "the chip's own words are hidden: the status says them once");
        assert_eq!(inside(&rt, "badge", "badge-text").text.as_deref(), Some("×12"));
    }
}

#[test]
fn chat_tool_repeat_badge_is_a_quiet_chip_on_layer_02() {
    for t in both() {
        let rt = mount(t, badge);
        let b = info(&rt, "badge");
        assert_eq!(b.rect[3], BADGE_H);
        assert_eq!((b.fill, b.border_color), (t.k.c.layer_02, Some(t.border())));
        assert_eq!(inside(&rt, "badge", "badge-text").text_color, Some(t.muted()));
        assert!(b.rect[2] > BADGE_H, "wider than tall: room for the digits");
    }
}
