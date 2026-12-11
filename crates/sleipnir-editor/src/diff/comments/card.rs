//! [`CommentCard`]: a saved comment as the viewer shows it under its line.
//!
//! ```ignore
//! CommentCard::new(format!("comment-{}", c.id), c)
//!     .on_delete(|s: &mut App, id: &str, _: &mut Tx| { s.comments.remove(id); })
//!     .build(t)
//! ```
//!
//! A band on the comment wash ([`CodeLook::comment`](crate::look::CodeLook)): the lines it is
//! on (muted, "Line 12" or "Lines 12 to 15"), a Delete button at the trailing end, and the text
//! under them, wrapped. It follows the locale's direction; the comment's own text takes its
//! direction from what it says.
//!
//! - **Accessibility**: a group named "Comment on line 12" (the lines in words), its text read
//!   as itself, and a button named "Delete comment".
//! - **Keys**: `<key>` (the group), `<key>-lines`, `<key>-text`, `<key>-delete`, and the
//!   hairlines `<key>-top` and `<key>-bottom`.

use rune::{Direction, El, Tx, col, row};
use rune_kit::{ControlSize, IconButton, IconButtonVariant};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{TextRole, Theme};
use sleipnir_ui::icons;

use super::frame::{GAP, frame};
use super::store::{LineComment, lines_caption, lines_label};
use crate::find::{flow, rtl};

/// A hook that puts the app's delete handler on the button, once the builder knows the id.
type DeleteHook = Box<dyn FnOnce(IconButton, &str) -> IconButton>;

/// `CommentCard::new("comment-c1", &comment).on_delete(..).build(t)`.
pub struct CommentCard {
    key: String,
    id: String,
    /// The lines in words, mid-sentence (the group's name) and as the caption.
    lines: String,
    caption: String,
    text: String,
    delete: Option<DeleteHook>,
}

impl CommentCard {
    /// A card keyed `key` for `comment`.
    pub fn new(key: impl Into<String>, comment: &LineComment) -> Self {
        let range = comment.range;
        Self {
            key: key.into(),
            id: comment.id.clone(),
            lines: lines_label(range),
            caption: lines_caption(range),
            text: comment.text.clone(),
            delete: None,
        }
    }

    /// Delete pressed: the comment's id, for the app to `remove`.
    pub fn on_delete<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.delete = Some(Box::new(move |button, id| {
            let id = id.to_owned();
            button.on_press(move |s: &mut S, tx: &mut Tx| f(s, &id, tx))
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    pub(crate) fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, id, lines, caption, text, delete } = self;
        let part = |name: &str| format!("{key}-{name}");

        let name = t!("editor.diff.comment.delete");
        let mut button =
            IconButton::new(&icons::TRASH).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).label(name).help(name);
        if let Some(hook) = delete {
            button = hook(button, &id);
        }
        let button = button.build(t.k).key(part("delete")).press_on_return();

        let said = t.typeset(TextRole::Description, caption).key(part("lines")).color(t.muted()).truncate().grow(1.0).min_w(0.0);
        let head = row().w_full().gap(GAP).center_y().dir(flow(rtl)).child(said).child(button);
        let words = t.typeset(TextRole::Row, text).key(part("text")).color(t.text()).dir(Direction::Auto).wrap().selectable(true);
        let body = col().gap(GAP).child(head).child(words);

        frame(t, &key, t!("editor.diff.comment.label", lines = lines), flow(rtl), body)
    }
}
