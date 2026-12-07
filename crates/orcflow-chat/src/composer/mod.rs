//! The composer: where the user writes, and its Send and Stop button.
//!
//! [`Composer`] is the raised dock: attachment chips, the text (rune-kit's `TextArea`, growing
//! from one line to [`COMPOSER_MAX_H`]) and a toolbar with the [`SubmitButton`] at its end.
//! [`AttachmentChips`] is the row of chips on its own. Ported from opencode-rune's session-view
//! `composer` (MIT, see `NOTICE`) without its editor, pickers, dictation, mentions, slash
//! commands and drop zone.

pub mod chips;
pub mod dock;
pub mod submit;

pub use chips::{Attachment, AttachmentChips};
pub use dock::{COMPOSER_MAX_H, Composer, DOCK_INSET, toolbar_order};
pub use submit::SubmitButton;
