//! The ground a comment's card and its composer share: a full-width band on `CodeLook`'s
//! comment wash, padded, closed by a hairline above and below.

use rune::{Direction, El, col, el};
use sleipnir_ui::foundations::{SPACE, Theme};

use crate::look::CodeLook;

/// Inside the band: before and after the content, and above and below it.
const PAD_X: f32 = SPACE.lg;
const PAD_Y: f32 = SPACE.sm;
/// Between the band's lines (the lines it is on, the text, the buttons).
pub(super) const GAP: f32 = SPACE.sm;

/// The band keyed `key`: a group named `name`, laid out in `dir`, holding `body`. Its hairlines
/// are `<key>-top` and `<key>-bottom`.
pub(super) fn frame(t: Theme, key: &str, name: String, dir: Direction, body: El) -> El {
    let rule = |part: &str| el().key(format!("{key}-{part}")).w_full().h(t.hair).fill(t.border());
    col()
        .key(key.to_owned())
        .role("group")
        .label(name)
        .dir(dir)
        .w_full()
        .fill(CodeLook::new(t).comment)
        .child(rule("top"))
        .child(body.w_full().px(PAD_X).py(PAD_Y))
        .child(rule("bottom"))
}
