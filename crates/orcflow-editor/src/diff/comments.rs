//! Line comments on a diff: [`Comments`] (what the app keeps), [`CommentCard`] (a saved comment
//! under its line) and [`CommentComposer`] (the field a new one is written in).
//!
//! The viewer shows a widget under a line for each `Annotation` it is given and asks the app to
//! build it from the annotation's id, so the app's wiring is three small steps: "+" on a line
//! opens a draft, the annotation callback answers with the composer for the draft's id and a
//! card for any other, and saving adds the comment and closes the draft.
//!
//! ```ignore
//! struct App { diff: DiffState, comments: Comments, draft: TextEdit }
//!
//! let viewer = DiffViewer::new("diff", |s: &App| &s.diff, |s: &mut App| &mut s.diff)
//!     // "+" on a line (or a selected range) opens the composer under it.
//!     .on_comment(|s: &mut App, range: LineRange, _: &mut Tx| {
//!         if s.comments.draft().is_none() {
//!             s.draft = TextEdit::default(); // an open draft keeps its text, moved here
//!         }
//!         s.comments.open(range);
//!         s.comments.annotate(&mut s.diff);
//!     })
//!     // Every annotation: the draft's composer, or a saved comment's card.
//!     .annotation(move |s: &App, a: &Annotation| {
//!         if let Some(draft) = s.comments.draft().filter(|_| is_draft(&a.id)) {
//!             CommentComposer::new("composer", draft.range, &s.draft)
//!                 .on_edit(|s: &mut App| &mut s.draft)
//!                 .on_save(|s: &mut App, tx: &mut Tx| {
//!                     if let Some(draft) = s.comments.draft() {
//!                         s.comments.add(draft.range, &s.draft.text);
//!                     }
//!                     s.comments.close();
//!                     s.comments.annotate(&mut s.diff);
//!                     tx.focus_when_shown("diff", false); // back to the viewer's stop
//!                 })
//!                 .on_cancel(|s: &mut App, tx: &mut Tx| {
//!                     s.comments.close();
//!                     s.comments.annotate(&mut s.diff);
//!                     tx.focus_when_shown("diff", false);
//!                 })
//!                 .build(t)
//!         } else if let Some(comment) = s.comments.get(&a.id) {
//!             CommentCard::new(format!("comment-{}", a.id), comment)
//!                 .on_delete(|s: &mut App, id: &str, tx: &mut Tx| {
//!                     s.comments.remove(id);
//!                     s.comments.annotate(&mut s.diff);
//!                     tx.focus_when_shown("diff", false);
//!                 })
//!                 .build(t)
//!         } else {
//!             el() // an annotation the app no longer has
//!         }
//!     });
//! // After every change to the comments, `annotate` hands the diff their annotations (the
//! // viewer shows what the diff holds), and focus goes back to the viewer's stop.
//! ```
//!
//! Both widgets sit on one ground, [`CodeLook::comment`](crate::look::CodeLook): the code ground
//! with a faint wash of the accent, closed by a hairline above and below, padded, full width.
//! They follow the locale's direction; the diff's code does not.
//!
//! Pure and tested without a window: the [`Comments`] store (ids, blank text refused, the draft,
//! where annotations anchor), [`lines_label`] (the lines in words) and the composer's key
//! [`route`].

mod card;
mod composer;
mod frame;
mod store;

pub use card::CommentCard;
pub use composer::{CommentComposer, Route, is_blank, route};
pub use store::{Comments, DRAFT_ID, Draft, LineComment, anchor, is_draft, lines_caption, lines_label, ordered};

#[cfg(test)]
mod tests;
