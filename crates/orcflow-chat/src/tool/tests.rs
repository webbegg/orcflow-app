use super::*;

#[test]
fn chat_tool_rows_have_the_design_heights() {
    assert_eq!((TRIGGER_H, ERROR_H, BODY_INSET), (28.0, 24.0, 12.0));
}
