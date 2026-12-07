use super::*;

#[test]
fn chat_tool_flow_follows_the_locale_direction() {
    assert_eq!(flow(false), Direction::Ltr);
    assert_eq!(flow(true), Direction::Rtl);
}

#[test]
fn chat_tool_rows_have_the_design_heights() {
    assert_eq!((TRIGGER_H, ERROR_H, BODY_INSET), (28.0, 24.0, 12.0));
}
