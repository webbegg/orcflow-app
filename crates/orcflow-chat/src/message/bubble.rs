//! UserBubble: the user's turn, a bubble at the end of the line.
//!
//! Ported from opencode-rune's session-view `timeline/parts.rs` (`user_bubble`, `joins`), cut to
//! the bubble itself: its host, transcript, find highlights, mention badges, quote cards,
//! steer status and the chevron menu in its corner are not here (the corner menu is a follow-up).
//!
//! ```ignore
//! UserBubble::new("msg-3", &prompt)
//!     .joins(previous_is_a_prompt, next_is_a_prompt)
//!     .open(app.open.contains("msg-3"))
//!     .on_fold(|s: &mut App, open, _| s.toggle_fold("msg-3", open))
//!     .build(t)
//! ```
//!
//! - **Look**: [`TextRole::Body`] text on `layer_02` (`layer_01` and muted ink while
//!   [`pending`](UserBubble::pending), a prompt sent but not yet delivered), [`RADIUS`]`.xl`
//!   corners, [`SPACE`]`.md` by `.sm` inside.
//! - **Width**: at most [`LANE`] of the column the bubble is in, and never past [`BUBBLE_MAX`].
//! - **Direction**: the bubble sits at the end of its line, the right in a left-to-right locale
//!   and the left in a right-to-left one ([`flow`]); its lines each read their own way.
//! - **Runs**: [`joins`](UserBubble::joins) tells a bubble that another prompt sits above or below
//!   it: the corners that meet tighten to [`RADIUS`]`.sm` ([`corners`]). The bubble brings no room
//!   of its own: the gap between parts is the rhythm's ([`gap_before`](crate::turn::gap_before),
//!   [`RUN`](crate::turn::rhythm::RUN) between prompts), which the app puts on each part.
//! - **Fold**: with [`on_fold`](UserBubble::on_fold) set, a prompt of more than
//!   [`FOLD_OVER`](super::fold::FOLD_OVER) lines at the bubble's width shows
//!   [`FOLD_SHOW`](super::fold::FOLD_SHOW) of them under a fade, and a Read more / Show less
//!   toggle. The app holds `open`; the words are laid out whole, so selecting copies them all.
//!   The lines are counted at the width the bubble's line was laid out at (the first build,
//!   before any layout, at the widest a bubble gets). When that width differs from what the
//!   build counted at, Rune builds the view again in the same frame, so a prompt that folds
//!   only at a narrow width is never drawn whole in the first frame, and a window that crosses
//!   the threshold refolds in the frame that lays out its new width (both pinned in tests).
//!   When the prompt no longer folds the toggle goes, whatever `open` says. The count is
//!   remembered per bubble and skipped for a prompt too short to pass the limit
//!   ([`fold::cannot_fold`]), so a rebuild does not measure it again.
//! - **Accessibility**: the bubble is a `group` named "You: " and its words, or "You, not yet
//!   sent: " while [`pending`](UserBubble::pending), so the two states read apart; the words
//!   themselves are hidden from the tree (the name holds them), and the toggle is a `button`
//!   that reads expanded or collapsed. The name holds the whole prompt even while it is folded:
//!   assistive technology reads every word (the fold is a visual shortcut) and copy gets all of
//!   them.
//!
//! Parts, keyed `<key>`, `<key>-bubble`, `<key>-attachments`, `<key>-text`, `<key>-fold` and
//! `<key>-toggle`. The bubble reads the width of its own line (`<key>`) from the last frame to
//! count lines, so the first frame counts at the widest the bubble gets.

use orcflow_i18n::t;
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use rune::{Direction, El, Tx, col, row, text};

use super::fold::{self, OnFold};

/// The bubble's widest: about 64 characters of body text (opencode's 570.5).
pub const BUBBLE_MAX: f32 = 570.0;
/// The share of its column a bubble takes at most.
pub const LANE: f32 = 0.82;

/// The padding inside the bubble, sideways and up and down.
const PAD_X: f32 = SPACE.md;
const PAD_Y: f32 = SPACE.sm;
/// The room between the attachments and the words.
const INNER_GAP: f32 = SPACE.sm;

/// The direction the bubble's line lays out in for a locale that runs right to left (`rtl`):
/// the end of the line is then the left.
pub const fn flow(rtl: bool) -> Direction {
    if rtl { Direction::Rtl } else { Direction::Ltr }
}

/// The bubble's corners (leading top, trailing top, trailing bottom, leading bottom) for a
/// bubble with another prompt `above` and `below` it: the trailing corners, which face the
/// column's end where the run stacks, tighten where they meet. They follow the line's direction.
pub const fn corners(above: bool, below: bool) -> [f32; 4] {
    let round = RADIUS.xl;
    [round, if above { RADIUS.sm } else { round }, if below { RADIUS.sm } else { round }, round]
}

/// How wide the bubble's words wrap in a column `column` points wide: the bubble's lane, up to
/// [`BUBBLE_MAX`], less its padding.
pub fn text_width(column: f32) -> f32 {
    ((column * LANE).min(BUBBLE_MAX) - 2.0 * PAD_X).max(0.0)
}

fn rtl() -> bool {
    orcflow_i18n::direction() == orcflow_i18n::Direction::Rtl
}

/// `UserBubble::new("msg-3", "Please fix the build").build(t)`.
pub struct UserBubble {
    key: String,
    text: String,
    above: bool,
    below: bool,
    pending: bool,
    attachments: Vec<El>,
    open: bool,
    on_fold: Option<OnFold>,
}

impl UserBubble {
    /// A bubble keyed `key` holding the prompt `text`.
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self { key: key.into(), text: text.into(), above: false, below: false, pending: false, attachments: Vec::new(), open: false, on_fold: None }
    }

    /// Another prompt sits `above` and/or `below` this one in its run: the corners between them
    /// tighten (the room between them is the app's, from the rhythm). Prompts with attachments
    /// or no words start a run of their own: the app says so by passing `false`.
    pub fn joins(mut self, above: bool, below: bool) -> Self {
        (self.above, self.below) = (above, below);
        self
    }

    /// Sent but not yet delivered: muted ink on the quieter `layer_01`.
    pub fn pending(mut self, pending: bool) -> Self {
        self.pending = pending;
        self
    }

    /// A row of the app's attachments above the words (their own elements, keyed by the app).
    pub fn attachments(mut self, attachments: Vec<El>) -> Self {
        self.attachments = attachments;
        self
    }

    /// Whether the app holds this prompt's fold open: all its lines show.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Lets a long prompt fold, and what pressing its toggle does: `f` gets the state the fold
    /// should take (`open`), which the app holds and passes back with [`open`](Self::open).
    /// Without it a long prompt shows whole, as nothing could open it.
    pub fn on_fold<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_fold = Some(Box::new(move |link, open| link.on_toggle(move |s: &mut S, tx: &mut Tx| f(s, !open, tx))));
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, text: body, above, below, pending, attachments, open, on_fold } = self;
        let font = t.font(TextRole::Body);
        let (ink, fill) = if pending { (t.muted(), t.k.c.layer_01) } else { (t.text(), t.k.c.layer_02) };
        let column = rune::memo::layout_with(&key, |r| r[2]).unwrap_or(BUBBLE_MAX / LANE);
        let folds = on_fold.is_some() && fold::folds(fold::lines_cached(&key, &body, text_width(column), font));
        let who = if pending { t!("chat.you_pending") } else { t!("chat.you") };
        let name = format!("{who}: {body}");

        let mut face = col()
            .key(format!("{key}-bubble"))
            .role("group")
            .label(name)
            .shrink()
            .gap(INNER_GAP)
            .px(PAD_X)
            .py(PAD_Y)
            .corners(corners(above, below))
            .fill(fill);
        if !attachments.is_empty() {
            face = face.child(row().key(format!("{key}-attachments")).gap(SPACE.sm).flex_wrap().justify_end().children(attachments));
        }
        if !body.trim().is_empty() {
            let words = text(body).key(format!("{key}-text")).font(font).color(ink).wrap_anywhere().selectable(true).dir_by_paragraph().a11y_hidden();
            face = face.child(if folds && !open { fold::clipped(&key, words, font) } else { words });
        }
        if let (true, Some(on_fold)) = (folds, on_fold) {
            face = face.child(fold::toggle(t, &key, open, on_fold));
        }

        let lane = row().key(format!("{key}-lane")).w_frac(LANE).max_w(BUBBLE_MAX).justify_end().child(face);
        row().key(key).w_full().justify_end().dir(flow(rtl)).child(lane)
    }
}

#[cfg(test)]
mod tests;
