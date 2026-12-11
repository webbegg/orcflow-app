//! Tip: a quiet, dismissible hint (opencode's tips).
//!
//! A card with a leading info icon, a "Tip" label, the tip's text (it wraps), an optional
//! "Next tip" link and an optional "2 of 5" count (tabular, so the digits do not shift), and a
//! close cross at the trailing corner. Pure presentation: which tip shows, when, and how often
//! stay with the app's own pacing queue. It reads as a `note` named `Tip: <text>`; the parts
//! inside it are decoration, except the two controls, the link and the cross.
//!
//! ```ignore
//! Tip::new("tip", "Press ⌘K to open the palette.")
//!     .count(2, 5)
//!     .on_next(|s: &mut App, _| s.next_tip())
//!     .on_dismiss(|s: &mut App, _| s.hide_tip())
//!     .build(t)
//! ```

use rune::{El, Tx, col, icon, row};
use rune_kit::Acts;

use crate::elements::link::Link;
use crate::focus::FocusExt;
use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;
use crate::widgets::DIALOG_CLOSE;

/// The leading icon, and the slot it sits in: as tall as the label's line, so they centre on
/// each other.
const ICON: f32 = METRICS.icon;
const ICON_SLOT_H: f32 = 20.0;
/// The card's padding and the gap between its icon, words and cross.
const PAD: f32 = SPACE.md;
const GAP: f32 = SPACE.md;
/// Between the header, the text and the link.
const WORDS_GAP: f32 = SPACE.xs;
/// The close cross's square and glyph.
const CLOSE: f32 = 20.0;
const CLOSE_ICON: f32 = 14.0;

/// `Tip::new("tip", "text").count(2, 5).on_next(..).on_dismiss(..).build(t)`.
pub struct Tip {
    key: String,
    text: String,
    label: String,
    next_label: String,
    count: Option<(usize, usize)>,
    next: Acts,
    has_next: bool,
    dismiss: Acts,
}

impl Tip {
    /// A tip keyed `key`, saying `text`.
    pub fn new(key: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            label: sleipnir_i18n::t!("feedback.tip").into(),
            next_label: sleipnir_i18n::t!("feedback.tip.next").into(),
            count: None,
            next: Acts::new(),
            has_next: false,
            dismiss: Acts::new(),
        }
    }

    /// The words "Tip" and "Next tip", where the app's catalogue's won't do.
    pub fn labels(mut self, tip: impl Into<String>, next: impl Into<String>) -> Self {
        self.label = tip.into();
        self.next_label = next.into();
        self
    }

    /// Which tip of how many this is, shown "2 of 5".
    pub fn count(mut self, index: usize, total: usize) -> Self {
        self.count = Some((index, total));
        self
    }

    /// A "Next tip" link under the text.
    pub fn on_next<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.next.press_tx(f);
        self.has_next = true;
        self
    }

    /// Closing the tip, by the cross at its trailing corner. Without it the card has no cross.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.dismiss.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let lead = row().key("icon").w(ICON).h(ICON_SLOT_H).center().a11y_hidden().child(icon(&icons::INFO, ICON).key("glyph").color(c.icon_base));
        let mut header = row()
            .key("header")
            .w_full()
            .center_y()
            .gap(SPACE.sm)
            .child(t.typeset(TextRole::Group, self.label.clone()).key("label").grow(1.0).a11y_hidden());
        if let Some((index, total)) = self.count {
            let style = t.tabular(t.font(TextRole::Meta));
            let count = sleipnir_i18n::t!("feedback.tip.count", index = index, total = total);
            header = header.child(rune::text(count).key("count").font(style).color(t.faint()).a11y_hidden());
        }
        let mut words = col()
            .key("words")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(WORDS_GAP)
            .child(header)
            .child(t.typeset(TextRole::Row, self.text.clone()).key("text").color(t.muted()).wrap().w_full().a11y_hidden());
        if self.has_next {
            let mut link = Link::new(self.next_label).text(TextRole::Description).build(t).key("next");
            link = self.next.apply(link, true);
            words = words.child(row().key("actions").child(link));
        }
        let close = (!self.dismiss.is_empty()).then(|| {
            let button = row()
                .key("dismiss")
                .role("button")
                .label(sleipnir_i18n::t!("common.dismiss"))
                .focusable(true)
                .focus_default(t.p)
                .size(CLOSE, CLOSE)
                .radius(RADIUS.sm)
                .center()
                .hover(c.hover)
                .press(c.pressed)
                .hover_motion(motion::INSTANT, motion::INSTANT)
                .child(icon(&DIALOG_CLOSE, CLOSE_ICON).key("glyph").color(c.icon_muted).a11y_hidden());
            self.dismiss.apply(button, true)
        });
        row()
            .key(self.key)
            .role("note")
            .label(format!("{}: {}", self.label, self.text))
            .w_full()
            .gap(GAP)
            .padding(PAD)
            .radius(RADIUS.lg)
            .fill(c.layer_01)
            .border(t.hair, t.border_muted())
            .child(lead)
            .child(words)
            .children(close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    const TEXT: &str = "Press ⌘K to open the palette from anywhere.";

    fn full(t: Theme<'static>) -> El {
        Tip::new("tip", TEXT)
            .count(2, 5)
            .on_next(|s: &mut Mounted, _: &mut Tx| s.log.push("next"))
            .on_dismiss(|s: &mut Mounted, _: &mut Tx| s.log.push("dismiss"))
            .build(t)
    }

    fn bare(t: Theme<'static>) -> El {
        Tip::new("tip", TEXT).build(t)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn feedback_tip_is_a_note_named_by_its_text() {
        for t in both() {
            let rt = mount(t, full);
            let tip = info(&rt, "tip");
            assert_eq!(tip.role, "note");
            assert_eq!(tip.label.as_deref(), Some("Tip: Press ⌘K to open the palette from anywhere."));
            assert_eq!(inside(&rt, "tip", "text").text.as_deref(), Some(TEXT));
            assert_eq!(inside(&rt, "tip", "label").text.as_deref(), Some("Tip"));
            assert!(a11y(&rt, "text").is_none() && a11y(&rt, "label").is_none() && a11y(&rt, "count").is_none());
        }
    }

    #[test]
    fn feedback_tip_next_and_dismiss_fire() {
        for t in both() {
            let mut rt = mount(t, full);
            let (next, dismiss) = (info(&rt, "next"), info(&rt, "dismiss"));
            assert_eq!((next.role, next.label.as_deref()), ("link", Some("Next tip")));
            assert_eq!((dismiss.role, dismiss.label.as_deref()), ("button", Some("Dismiss")));
            assert!(next.focusable && dismiss.focusable);
            click(&mut rt, "next");
            click(&mut rt, "dismiss");
            assert_eq!(rt.state.log, ["next", "dismiss"]);
        }
    }

    #[test]
    fn feedback_tip_shows_a_count_only_when_given() {
        for t in both() {
            let (with, without) = (mount(t, full), mount(t, bare));
            assert_eq!(info(&with, "count").text.as_deref(), Some("2 of 5"));
            assert!(!has(&without, "count"));
        }
    }

    #[test]
    fn feedback_tip_without_handlers_has_no_link_and_no_cross() {
        let rt = mount(both()[0], bare);
        assert!(!has(&rt, "next") && !has(&rt, "dismiss"));
        assert!(has(&rt, "text") && has(&rt, "icon"));
    }

    #[test]
    fn feedback_tip_text_wraps_inside_its_card() {
        fn narrow(t: Theme<'static>) -> El {
            row().w(240.0).child(Tip::new("tip", "A tip long enough that it must wrap onto a second line of this narrow card.").build(t))
        }
        let rt = mount(both()[0], narrow);
        let (tip, text) = (info(&rt, "tip"), info(&rt, "text"));
        assert!(text.wrap && text.text_size.is_some_and(|s| s[1] > 16.0), "{:?}", text.text_size);
        assert!(text.rect[0] + text.rect[2] <= tip.rect[0] + tip.rect[2]);
    }
}
