use super::*;

#[test]
fn editor_find_flow_follows_the_locale_direction() {
    assert_eq!(flow(false), Direction::Ltr);
    assert_eq!(flow(true), Direction::Rtl);
    assert!(!rtl(), "the default locale reads left to right");
}
