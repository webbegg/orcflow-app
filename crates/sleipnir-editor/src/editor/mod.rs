//! The editor: an editable file on rune-kit's public `CodeEditor`, and the status line under it.
//!
//! [`Editor`] sets `CodeEditor` on our tokens (the code face at [`LINE_H`](crate::look::LINE_H),
//! our syntax colours, line numbers, the active line, matching brackets, our scroll bar) and adds
//! no behaviour of its own: typing, the caret, undo, indentation and the keys are rune-kit's. The
//! app holds the `TextEdit` and says where with `on_edit`. [`StatusLine`] is the quiet row
//! beneath it ("Ln 12, Col 4 · Rust · Spaces: 4 · LF"), from the pure [`caret_position`] and
//! [`line_ending`].
//!
//! Code always reads left to right; the status row's order follows the locale's direction.

pub mod code;
pub mod status;

use rune::Direction;

pub use code::Editor;
pub use status::{Indent, LineEnding, StatusLine, caret_position, line_ending};

/// The direction a row lays out in for a locale that runs right to left (`rtl`): the first part
/// of the status line is then at the right. Every piece takes it from here, with [`rtl`] for the
/// locale in use.
pub(crate) const fn flow(rtl: bool) -> Direction {
    if rtl { Direction::Rtl } else { Direction::Ltr }
}

/// Whether the locale in use runs right to left: the probe every piece's `build` hands to its
/// `build_in(t, rtl)`, which tests call with either value.
pub(crate) fn rtl() -> bool {
    sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_status_flow_follows_the_locale_direction() {
        assert_eq!(flow(false), Direction::Ltr);
        assert_eq!(flow(true), Direction::Rtl);
        assert!(!rtl(), "the default locale reads left to right");
    }
}
