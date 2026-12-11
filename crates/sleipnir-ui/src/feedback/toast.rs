//! ToastCard: one toast, as a stack shows it (the shell's toast card, on tokens).
//!
//! A 340 pt card on `layer1` at the floating elevation: an optional tone icon, the title over
//! its wrapping body and an optional action, and a close cross at the top trailing corner. It
//! enters from its edge (8 pt off, fading in) and leaves the same way. It reads as a `group`
//! named by its title and described by its body; the inner parts are keyed from the card's key (`{key}-icon`,
//! `{key}-title`, `{key}-body`, `{key}-action`, `{key}-dismiss`), and the action and the cross
//! are buttons. The stack and its timers stay with the app (the shell's toast host).
//!
//! ```ignore
//! ToastCard::new("toast-7", "Export finished")
//!     .tone(Tone::Success)
//!     .body("12 files saved to Documents.")
//!     .on_action("Show", show)
//!     .on_dismiss(close)
//!     .from_top(true)
//!     .build(t)
//! ```

use rune::{Curve, Easing, El, Icon, Transition, Tx, col, icon, row};

use super::alert::{tone_icon as notice_icon, tone_icon_ink};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme, Tone, motion};
use crate::widgets::DIALOG_CLOSE;

/// A card's width.
pub const W: f32 = 340.0;
/// The padding: more on the leading side, where the icon sits, than on the close cross's.
const PAD_LEAD: f32 = SPACE.md + SPACE.xxs;
const PAD_TRAIL: f32 = SPACE.sm + SPACE.xxs;
const PAD_Y: f32 = SPACE.sm + SPACE.xxs;
/// Between the icon, the words and the cross.
const GAP: f32 = SPACE.md;
/// The tone icon, and the slot it sits in: as tall as the title's first line, so the two are
/// centred on each other.
const ICON: f32 = METRICS.icon;
const ICON_SLOT_H: f32 = 20.0;
/// Between the title, the body and the action.
const WORDS_GAP: f32 = SPACE.xxs;
/// The action: its height, its sides, and its room above.
const ACTION_H: f32 = 26.0;
const ACTION_PX: f32 = SPACE.sm + SPACE.xxs;
const ACTION_TOP: f32 = SPACE.xs + SPACE.xxs;
/// The close cross's square and glyph.
const CLOSE: f32 = 20.0;
const CLOSE_ICON: f32 = 14.0;
/// How far a card starts off its place, from above or below.
pub const ENTER_OFFSET: f32 = SPACE.sm;
/// A card arriving, and leaving: out is quicker than in.
pub const ENTER: Curve = Curve::tween(0.2, Easing::EASE_OUT);
pub const EXIT: Curve = Curve::tween(0.15, Easing::EASE_IN);

const _: () = assert!(RADIUS.lg == 8.0);

/// `ToastCard::new("toast-7", "Saved").tone(Tone::Success).body("..").on_dismiss(close).build(t)`.
pub struct ToastCard {
    key: String,
    title: String,
    tone: Tone,
    body: Option<String>,
    action: Option<(String, Acts)>,
    dismiss: Acts,
    from_top: bool,
}

impl ToastCard {
    /// A card keyed `key` (its parts are keyed from it) and named by `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), tone: Tone::Neutral, body: None, action: None, dismiss: Acts::new(), from_top: false }
    }

    /// Info, Success, Warning and Danger lead with their icon; Neutral and Accent have none.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A line or two under the title, muted; it wraps. Blank means none.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into()).filter(|b| !b.trim().is_empty());
        self
    }

    /// A bordered button under the words.
    pub fn on_action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.action = Some((label.into(), acts));
        self
    }

    /// Closing it, by the cross at its top trailing corner. Without it the card has no cross.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.dismiss.press_tx(f);
        self
    }

    /// The card's stack grows down from the top edge: it enters from above (else from below).
    pub fn from_top(mut self, on: bool) -> Self {
        self.from_top = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;
        let part = |name: &str| format!("{key}-{name}");

        let lead = toast_icon(t, self.tone).map(|(glyph, ink)| {
            row().key(part("icon")).w(ICON).h(ICON_SLOT_H).center().a11y_hidden().child(icon(glyph, ICON).key("glyph").color(ink))
        });
        let description = self.body.clone();
        let body = self.body.map(|b| t.typeset(TextRole::Row, b).key(part("body")).color(t.muted()).wrap().w_full().a11y_hidden());
        let action = self.action.map(|(label, acts)| {
            let button = row()
                .key(part("action"))
                .role("button")
                .label(label.clone())
                .focusable(true)
                .focus_default(t.p)
                .h(ACTION_H)
                .px(ACTION_PX)
                .radius(RADIUS.md)
                .center_y()
                .border(t.hair, t.border_muted())
                .hover(c.hover)
                .press(c.pressed)
                .hover_motion(motion::INSTANT, motion::INSTANT)
                .child(t.typeset(TextRole::Strong, label).key("label").a11y_hidden());
            row().mt(ACTION_TOP - WORDS_GAP).child(acts.apply(button, true))
        });
        let words = col()
            .key(part("words"))
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(WORDS_GAP)
            .child(t.typeset(TextRole::Strong, self.title.clone()).key(part("title")).wrap().w_full().a11y_hidden())
            .children(body)
            .children(action);
        let close = (!self.dismiss.is_empty()).then(|| {
            let button = row()
                .key(part("dismiss"))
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
        let from = if self.from_top { -ENTER_OFFSET } else { ENTER_OFFSET };
        let card = row()
            .key(key)
            .role("group")
            .label(self.title)
            .w(W)
            .gap(GAP)
            .pl(PAD_LEAD)
            .pr(PAD_TRAIL)
            .py(PAD_Y)
            .radius(RADIUS.lg)
            .fill(c.layer_01)
            .transition(Transition::offset(0.0, from).combined(Transition::opacity()))
            .transition_motion(ENTER, EXIT)
            .children(lead)
            .child(words)
            .children(close);
        // Heard after the title: the body's words are on the card, not its hidden text.
        let card = match description {
            Some(body) => card.description(body),
            None => card,
        };
        t.elevate(card, Elevation::Floating)
    }
}

/// The icon a toast of `tone` leads with, and its ink: every notice's, but a neutral or accent
/// toast has none. A list of past toasts draws its rows' icons with it, so they match the cards.
pub fn toast_icon(t: Theme, tone: Tone) -> Option<(&'static Icon, rune::Color)> {
    match tone {
        Tone::Neutral | Tone::Accent => None,
        _ => Some((notice_icon(tone), tone_icon_ink(t, tone))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, mount};

    fn view(t: Theme<'static>) -> El {
        col()
            .gap(SPACE.sm)
            .child(
                ToastCard::new("full", "Export finished")
                    .tone(Tone::Success)
                    .body("12 files saved to Documents.")
                    .on_action("Show", |s: &mut Mounted, _: &mut Tx| s.log.push("action"))
                    .on_dismiss(|s: &mut Mounted, _: &mut Tx| s.log.push("dismiss"))
                    .build(t),
            )
            .child(ToastCard::new("plain", "Copied").build(t))
    }

    fn tones(t: Theme<'static>) -> El {
        let mut stack = col().gap(SPACE.xs);
        for tone in Tone::ALL {
            stack = stack.child(ToastCard::new(format!("t-{}", tone.name()), tone.name()).tone(tone).build(t));
        }
        stack
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn feedback_toast_card_keys_its_parts_from_its_key() {
        for t in both() {
            let rt = mount(t, view);
            for part in ["icon", "title", "body", "action", "dismiss"] {
                assert!(has(&rt, &format!("full-{part}")), "full-{part}");
            }
            assert!(has(&rt, "plain-title") && !has(&rt, "plain-body") && !has(&rt, "plain-action") && !has(&rt, "plain-dismiss"));
            assert_eq!(info(&rt, "full-title").text.as_deref(), Some("Export finished"));
            assert_eq!(info(&rt, "full-body").text.as_deref(), Some("12 files saved to Documents."));
        }
    }

    #[test]
    fn feedback_toast_card_is_a_340_wide_floating_group_named_by_its_title() {
        for t in both() {
            let rt = mount(t, view);
            let card = info(&rt, "full");
            assert_eq!((card.rect[2], card.radius, card.fill), (W, RADIUS.lg, t.k.c.layer_01));
            assert_eq!((card.role, card.label.as_deref()), ("group", Some("Export finished")));
            let node = a11y(&rt, "full").expect("the card is in the tree");
            assert_eq!(node["description"].as_str(), Some("12 files saved to Documents."), "described by its body");
            assert!(card.inset[0] == PAD_LEAD && card.inset[2] == PAD_TRAIL && card.inset[1] == PAD_Y, "{:?}", card.inset);
            // One name: the parts inside it stay out of the accessibility tree.
            assert!(a11y(&rt, "full-title").is_none() && a11y(&rt, "full-body").is_none() && a11y(&rt, "full-icon").is_none());
        }
    }

    #[test]
    fn feedback_toast_card_has_an_icon_only_for_tones_that_have_one() {
        for t in both() {
            let rt = mount(t, tones);
            for tone in Tone::ALL {
                let icon = has(&rt, &format!("t-{}-icon", tone.name()));
                let expect = matches!(tone, Tone::Info | Tone::Success | Tone::Warning | Tone::Danger);
                assert_eq!(icon, expect, "{}", tone.name());
            }
            let slot = info(&rt, "t-Info-icon").rect;
            assert_eq!((slot[2], slot[3]), (ICON, ICON_SLOT_H));
        }
    }

    #[test]
    fn feedback_toast_card_action_and_dismiss_are_named_buttons_that_fire() {
        for t in both() {
            let mut rt = mount(t, view);
            let (action, dismiss) = (info(&rt, "full-action"), info(&rt, "full-dismiss"));
            assert_eq!((action.role, action.label.as_deref(), action.rect[3]), ("button", Some("Show"), ACTION_H));
            assert_eq!((dismiss.role, dismiss.label.as_deref()), ("button", Some("Dismiss")));
            assert_eq!((dismiss.rect[2], dismiss.rect[3]), (CLOSE, CLOSE));
            assert!(action.focusable && dismiss.focusable);
            click(&mut rt, "full-action");
            click(&mut rt, "full-dismiss");
            assert_eq!(rt.state.log, ["action", "dismiss"]);
        }
    }

    #[test]
    fn feedback_toast_card_body_wraps_under_the_title() {
        fn long(t: Theme<'static>) -> El {
            ToastCard::new("long", "Title").body("A body long enough that it cannot fit on one line of a 340 point card, so it wraps.").build(t)
        }
        let rt = mount(both()[0], long);
        let (title, body) = (info(&rt, "long-title"), info(&rt, "long-body"));
        assert!(body.wrap && body.text_size.is_some_and(|s| s[1] > 20.0), "{:?}", body.text_size);
        assert!(body.rect[1] > title.rect[1]);
        assert!(body.rect[0] + body.rect[2] <= info(&rt, "long").rect[0] + W);
    }
}
