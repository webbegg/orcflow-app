//! Alert, Banner and Callout: a notice in a tone.
//!
//! - [`Alert`]: a tinted panel (hex's `error_panel` / `dismissible_error_panel` for every
//!   [`Tone`]): the tone's icon, a title in the tone's ink over a muted, wrapping detail, an
//!   optional action and an optional ghost ×. It is a live region: `alert` for danger and
//!   warning, `status` for the rest, named by its title and described by its detail.
//! - [`Banner`]: a full-width strip that sits on top of a page: no corners, a hairline under
//!   it, the tone's fill, one line (icon, message, action, ×). Named by its message.
//! - [`Callout`]: a quiet note in body text (rune-kit's `> [!note]`): a 2 pt rule in the
//!   tone's ink, an optional bold title and a wrapping body. Not interactive.
//!
//! Colour never carries the meaning alone: the icon and the words say it. The texts inside stay
//! out of the accessibility tree; parts are keyed `<key>-icon`, `-message`, `-title`, `-detail`,
//! `-action`, `-dismiss` (and `-rule`, `-content` of a callout) from the key the caller gives.
//! An alert or a callout takes the width its parent gives it (give it a `.w(..)`, or a column
//! that stretches).

use rune::{Color, El, Icon, Tx, col, el, icon, row};
use rune_kit::{Acts, Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use crate::icons;

/// An alert's sides: the text rail of its panel; with a × the trailing side is tighter, so the
/// button sits level with the icon's inset.
const ALERT_PX: f32 = SPACE.md;
const ALERT_PX_END: f32 = SPACE.sm;
/// An alert's room above and below its copy.
const ALERT_PY: f32 = SPACE.sm;
/// A banner's room above and below its line, and from its sides.
const BANNER_PY: f32 = SPACE.sm;
const BANNER_PX: f32 = SPACE.lg;
/// The icon to the words, the words to the controls.
const GAP: f32 = SPACE.sm;
/// A title to its detail.
const LINE_GAP: f32 = SPACE.xxs;
/// A callout's rule, and its gap from the words.
pub const CALLOUT_RULE_W: f32 = 2.0;
const CALLOUT_GAP: f32 = SPACE.md;

/// The icon a tone leads with: info and success and the like by what they say, neutral and
/// accent as a plain info mark.
pub fn tone_icon(tone: Tone) -> &'static Icon {
    match tone {
        Tone::Neutral | Tone::Accent | Tone::Info => &icons::INFO,
        Tone::Success => &icons::CIRCLE_CHECK,
        Tone::Warning => &icons::WARNING,
        Tone::Danger => &icons::CIRCLE_X,
    }
}

/// The ink of [`tone_icon`]: the tone's own for a status, the muted icon colour for neutral and
/// accent.
pub fn tone_icon_ink(t: Theme, tone: Tone) -> Color {
    match tone {
        Tone::Neutral | Tone::Accent => t.k.c.icon_muted,
        _ => t.tone(tone).icon,
    }
}

/// How assistive technology hears a notice of `tone`: `alert` (assertive) when something failed
/// or needs a look, `status` (polite) otherwise.
pub fn tone_role(tone: Tone) -> &'static str {
    match tone {
        Tone::Danger | Tone::Warning => "alert",
        _ => "status",
    }
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// A labelled press and what it runs.
struct Act {
    label: String,
    acts: Acts,
}

impl Act {
    fn new<S: 'static>(label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        Self { label: label.into(), acts }
    }
}

/// The small button and the ghost × at the end of a notice named `name`, keyed from `key`.
fn controls(t: Theme, key: &str, name: &str, action: Option<Act>, dismiss: Option<Acts>) -> Vec<El> {
    let mut out = Vec::new();
    if let Some(a) = action {
        let button = Button::new(a.label).variant(ButtonVariant::Neutral).control_size(ControlSize::Small).build(t.k);
        out.push(a.acts.apply(button, true).key(part(key, "action")));
    }
    if let Some(acts) = dismiss {
        let button = IconButton::new(&icons::CLOSE_SMALL)
            .variant(IconButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .label(sleipnir_i18n::t!("feedback.dismiss_named", name = name))
            .build(t.k);
        out.push(acts.apply(button, true).key(part(key, "dismiss")));
    }
    out
}

/// `Alert::new("sync", "Couldn't sync").tone(Tone::Danger).detail("Check your connection.")
/// .on_action("Retry", |s: &mut App, _| ..).on_dismiss(|s: &mut App, _| ..).build(t)`.
pub struct Alert {
    key: String,
    title: String,
    tone: Tone,
    detail: Option<String>,
    action: Option<Act>,
    dismiss: Option<Acts>,
}

impl Alert {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), tone: Tone::Neutral, detail: None, action: None, dismiss: None }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A second line, muted and wrapping: what happened, what to do. The alert's description.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }

    /// A small button at the end ("Retry"), named by `label`.
    pub fn on_action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(Act::new(label, f));
        self
    }

    /// A ghost × at the end, named `Dismiss <title>`.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.dismiss = Some(acts);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink = t.tone(self.tone);
        let key = self.key;
        let dismissible = self.dismiss.is_some();
        let mut message = col()
            .key(part(&key, "message"))
            .grow(1.0)
            .shrink()
            .gap(LINE_GAP)
            .child(t.typeset(TextRole::Strong, self.title.clone()).key(part(&key, "title")).color(ink.fg).wrap().a11y_hidden());
        if let Some(d) = &self.detail {
            message = message.child(t.typeset(TextRole::Description, d.clone()).key(part(&key, "detail")).wrap().a11y_hidden());
        }
        let mut panel = row()
            .key(key.clone())
            .role(tone_role(self.tone))
            .label(self.title.clone())
            .pl(ALERT_PX)
            .pr(if dismissible { ALERT_PX_END } else { ALERT_PX })
            .py(ALERT_PY)
            .gap(GAP)
            .center_y()
            .radius(RADIUS.md)
            .fill(ink.bg)
            .border(t.hair, ink.border)
            .child(icon(tone_icon(self.tone), t.metrics().icon).key(part(&key, "icon")).color(tone_icon_ink(t, self.tone)).a11y_hidden())
            .child(message)
            .children(controls(t, &key, &self.title, self.action, self.dismiss));
        if let Some(d) = self.detail {
            panel = panel.description(d);
        }
        panel
    }
}

/// `Banner::new("offline", "You're offline").tone(Tone::Warning).on_action("Retry", f).build(t)`:
/// a strip across the top of a page.
pub struct Banner {
    key: String,
    message: String,
    tone: Tone,
    action: Option<Act>,
    dismiss: Option<Acts>,
}

impl Banner {
    pub fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self { key: key.into(), message: message.into(), tone: Tone::Neutral, action: None, dismiss: None }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A small button after the message, named by `label`.
    pub fn on_action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(Act::new(label, f));
        self
    }

    /// A ghost × at the end, named `Dismiss <message>`.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.dismiss = Some(acts);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink = t.tone(self.tone);
        let key = self.key;
        // The hairline under the strip: pinned along its foot, over its fill.
        let rule = el().key(part(&key, "rule")).pin(Some(0.0), None, Some(0.0), Some(0.0)).h(t.hair).fill(ink.border).a11y_hidden();
        row()
            .key(key.clone())
            .role(tone_role(self.tone))
            .label(self.message.clone())
            .w_full()
            .px(BANNER_PX)
            .py(BANNER_PY)
            .gap(GAP)
            .center_y()
            .fill(ink.bg)
            .child(icon(tone_icon(self.tone), t.metrics().icon).key(part(&key, "icon")).color(tone_icon_ink(t, self.tone)).a11y_hidden())
            .child(
                t.typeset(TextRole::Row, self.message.clone()).key(part(&key, "message")).color(ink.fg).truncate().grow(1.0).shrink().a11y_hidden(),
            )
            .children(controls(t, &key, &self.message, self.action, self.dismiss))
            .child(rule)
    }
}

/// What a callout without a title is named: the word markdown's `> [!note]` gives the tone.
fn callout_word(tone: Tone) -> &'static str {
    match tone {
        Tone::Neutral | Tone::Accent | Tone::Info => sleipnir_i18n::t!("feedback.callout.note"),
        Tone::Success => sleipnir_i18n::t!("feedback.callout.success"),
        Tone::Warning => sleipnir_i18n::t!("feedback.callout.warning"),
        Tone::Danger => sleipnir_i18n::t!("feedback.callout.danger"),
    }
}

/// `Callout::new("beta", "Sync is in beta.").title("Heads up").tone(Tone::Warning).build(t)`: a
/// 2 pt rule in the tone's ink beside an optional bold title and a wrapping body, on no fill.
/// Read as a `note` named by its title (or the tone's word) and described by its body.
pub struct Callout {
    key: String,
    body: String,
    tone: Tone,
    title: Option<String>,
}

impl Callout {
    pub fn new(key: impl Into<String>, body: impl Into<String>) -> Self {
        Self { key: key.into(), body: body.into(), tone: Tone::Info, title: None }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A bold line over the body, in the tone's ink.
    pub fn title(mut self, s: impl Into<String>) -> Self {
        self.title = Some(s.into());
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink = t.tone(self.tone);
        let key = self.key;
        let mut content = col().key(part(&key, "content")).grow(1.0).shrink().gap(LINE_GAP);
        if let Some(title) = &self.title {
            content = content.child(t.typeset(TextRole::Strong, title.clone()).key(part(&key, "title")).color(ink.fg).wrap().a11y_hidden());
        }
        content = content.child(t.typeset(TextRole::Body, self.body.clone()).key(part(&key, "body")).wrap().a11y_hidden());
        let rule =
            el().key(part(&key, "rule")).w(CALLOUT_RULE_W).h_full().radius(CALLOUT_RULE_W / 2.0).fill(tone_icon_ink(t, self.tone)).a11y_hidden();
        row()
            .key(key)
            .role("note")
            .label(self.title.unwrap_or_else(|| callout_word(self.tone).to_owned()))
            .description(self.body)
            .gap(CALLOUT_GAP)
            .child(rule)
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    const W: f32 = 360.0;

    fn tone_key(prefix: &str, tone: Tone) -> String {
        format!("{prefix}-{}", tone.name().to_lowercase())
    }

    fn alerts(t: Theme<'static>) -> El {
        col().w(W).gap(SPACE.sm).children(Tone::ALL.map(|tone| {
            Alert::new(tone_key("alert", tone), format!("{} title", tone.name())).tone(tone).detail(format!("{} detail.", tone.name())).build(t)
        }))
    }

    #[test]
    fn feedback_alert_danger_is_an_alert_named_by_its_title() {
        for t in both() {
            let rt = mount(t, alerts);
            for tone in Tone::ALL {
                let key = tone_key("alert", tone);
                let node = a11y(&rt, &key).unwrap_or_else(|| panic!("{key} is in the tree"));
                let role = if matches!(tone, Tone::Danger | Tone::Warning) { "alert" } else { "status" };
                assert_eq!(node["role"], role, "{key}");
                assert_eq!(node["name"], format!("{} title", tone.name()), "{key}");
                assert_eq!(node["description"], format!("{} detail.", tone.name()), "{key}");
            }
            let a = a11y(&rt, "alert-danger").map(|n| n.to_string()).unwrap_or_default();
            assert!(a.contains("live-assertive"), "a danger alert is assertive: {a}");
            let a = a11y(&rt, "alert-info").map(|n| n.to_string()).unwrap_or_default();
            assert!(a.contains("live-polite"), "an info alert is polite: {a}");
        }
    }

    #[test]
    fn feedback_alert_paints_the_tones_panel_and_inks() {
        for t in both() {
            let rt = mount(t, alerts);
            for tone in Tone::ALL {
                let (key, ink) = (tone_key("alert", tone), t.tone(tone));
                let panel = info(&rt, &key);
                assert_eq!((panel.fill, panel.border_color, panel.radius), (ink.bg, Some(ink.border), RADIUS.md), "{key}");
                assert_eq!(inside(&rt, &key, &format!("{key}-title")).text_color, Some(ink.fg), "{key}");
                assert_eq!(inside(&rt, &key, &format!("{key}-detail")).text_color, Some(t.muted()), "{key}");
                assert_eq!(inside(&rt, &key, &format!("{key}-icon")).text_color, Some(tone_icon_ink(t, tone)), "{key}");
                assert_eq!(inside(&rt, &key, &format!("{key}-icon")).rect[2], t.metrics().icon, "{key}");
            }
            assert_eq!(tone_icon_ink(t, Tone::Neutral), t.k.c.icon_muted);
            assert_eq!(tone_icon_ink(t, Tone::Danger), t.tone(Tone::Danger).icon);
        }
    }

    #[test]
    fn feedback_alert_tones_pick_their_icons() {
        let same = |a: Tone, b: Tone| std::ptr::eq(tone_icon(a), tone_icon(b));
        assert!(same(Tone::Neutral, Tone::Info) && same(Tone::Accent, Tone::Info));
        for (a, b) in [(Tone::Success, Tone::Info), (Tone::Warning, Tone::Info), (Tone::Danger, Tone::Info), (Tone::Danger, Tone::Warning)] {
            assert!(!same(a, b), "{a:?} and {b:?} read differently");
        }
        assert!(std::ptr::eq(tone_icon(Tone::Danger), &icons::CIRCLE_X));
        assert!(std::ptr::eq(tone_icon(Tone::Success), &icons::CIRCLE_CHECK));
        assert!(std::ptr::eq(tone_icon(Tone::Warning), &icons::WARNING));
    }

    #[test]
    fn feedback_alert_inner_texts_are_hidden_from_a11y() {
        let rt = mount(both()[0], alerts);
        let tree = a11y(&rt, "alert-danger").map(|n| n.to_string()).unwrap_or_default();
        assert_eq!(tree.matches("Danger title").count(), 1, "the title is the name once: {tree}");
        assert_eq!(tree.matches("Danger detail.").count(), 1, "the detail is the description once: {tree}");
        for part in ["title", "detail", "icon"] {
            assert!(a11y(&rt, &format!("alert-danger-{part}")).is_none(), "{part} is out of the tree");
        }
    }

    fn with_controls(t: Theme<'static>) -> El {
        col().w(W).gap(SPACE.sm).child(
            Alert::new("sync", "Couldn't sync")
                .tone(Tone::Danger)
                .detail("Check your connection, then try again.")
                .on_action("Retry", |s: &mut Mounted, _: &mut Tx| s.log.push("retry"))
                .on_dismiss(|s: &mut Mounted, _: &mut Tx| s.log.push("dismiss"))
                .build(t),
        )
    }

    #[test]
    fn feedback_alert_action_and_dismiss_fire_their_own_callbacks() {
        for t in both() {
            let mut rt = mount(t, with_controls);
            let (action, dismiss) = (a11y(&rt, "sync-action"), a11y(&rt, "sync-dismiss"));
            assert_eq!(action.as_ref().map(|n| (n["role"].clone(), n["name"].clone())), Some(("button".into(), "Retry".into())));
            assert_eq!(dismiss.as_ref().map(|n| (n["role"].clone(), n["name"].clone())), Some(("button".into(), "Dismiss Couldn't sync".into())));
            click(&mut rt, "sync-action");
            assert_eq!(rt.state.log, ["retry"]);
            click(&mut rt, "sync-dismiss");
            assert_eq!(rt.state.log, ["retry", "dismiss"]);
            let (panel, button) = (info(&rt, "sync"), info(&rt, "sync-dismiss"));
            assert!(button.focusable && info(&rt, "sync-action").focusable);
            assert!(button.rect[0] + button.rect[2] <= panel.rect[0] + panel.rect[2], "the × stays inside the panel");
        }
    }

    #[test]
    fn feedback_alert_without_controls_has_none() {
        let rt = mount(both()[0], alerts);
        assert!(a11y(&rt, "alert-danger-action").is_none() && a11y(&rt, "alert-danger-dismiss").is_none());
    }

    #[test]
    fn feedback_alert_detail_wraps_inside_the_panel() {
        fn view(t: Theme<'static>) -> El {
            col().w(W).child(
                Alert::new("long", "Heads up")
                    .detail("A long detail line that has to wrap more than once before it reaches the end of a narrow panel like this one.")
                    .on_dismiss(|_: &mut Mounted, _: &mut Tx| {})
                    .build(t),
            )
        }
        let rt = mount(both()[0], view);
        let (panel, detail) = (info(&rt, "long"), info(&rt, "long-detail"));
        assert!(detail.rect[0] + detail.rect[2] <= panel.rect[0] + panel.rect[2]);
        assert!(detail.wrap && detail.rect[3] > both()[0].font(TextRole::Description).line_height * 1.5, "wrapped to several lines");
    }

    fn banners(t: Theme<'static>) -> El {
        col().w(W).gap(SPACE.sm).child(Banner::new("offline", "You're offline").tone(Tone::Warning).build(t)).child(
            Banner::new("update", "A new version is ready")
                .tone(Tone::Info)
                .on_action("Restart", |s: &mut Mounted, _: &mut Tx| s.log.push("restart"))
                .on_dismiss(|s: &mut Mounted, _: &mut Tx| s.log.push("close"))
                .build(t),
        )
    }

    #[test]
    fn feedback_banner_is_a_flat_full_width_strip_with_a_hairline() {
        for t in both() {
            let rt = mount(t, banners);
            let (strip, ink) = (info(&rt, "offline"), t.tone(Tone::Warning));
            assert_eq!((strip.radius, strip.fill, strip.rect[2]), (0.0, ink.bg, W));
            let rule = inside(&rt, "offline", "offline-rule");
            assert_eq!((rule.rect[3], rule.fill), (t.hair, ink.border));
            assert_eq!(rule.rect[1] + rule.rect[3], strip.rect[1] + strip.rect[3], "the hairline is under the strip");
            assert_eq!(inside(&rt, "offline", "offline-message").text_color, Some(ink.fg));
            let node = a11y(&rt, "offline");
            assert_eq!(node.as_ref().map(|n| (n["role"].clone(), n["name"].clone())), Some(("alert".into(), "You're offline".into())));
            assert_eq!(a11y(&rt, "update").map(|n| n["role"].clone()), Some("status".into()));
            assert!(a11y(&rt, "offline-message").is_none() && a11y(&rt, "offline-icon").is_none());
        }
    }

    #[test]
    fn feedback_banner_message_stays_on_one_line_and_controls_fire() {
        let mut rt = mount(both()[0], banners);
        let msg = info(&rt, "update-message");
        assert_eq!(msg.rect[3], info(&rt, "offline-message").rect[3], "one line each");
        click(&mut rt, "update-action");
        click(&mut rt, "update-dismiss");
        assert_eq!(rt.state.log, ["restart", "close"]);
        assert_eq!(a11y(&rt, "update-dismiss").map(|n| n["name"].clone()), Some("Dismiss A new version is ready".into()));
    }

    fn callouts(t: Theme<'static>) -> El {
        col().w(W).gap(SPACE.md).child(Callout::new("note", "Notes are saved as you type, in the folder you chose.").build(t)).child(
            Callout::new("warn", "Deleting a project can't be undone, and its history goes with it.").title("Careful").tone(Tone::Warning).build(t),
        )
    }

    #[test]
    fn feedback_callout_is_a_quiet_note_with_a_tone_rule() {
        for t in both() {
            let rt = mount(t, callouts);
            let (note, rule, body) = (info(&rt, "warn"), info(&rt, "warn-rule"), info(&rt, "warn-body"));
            let ink = t.tone(Tone::Warning);
            assert_eq!((rule.rect[2], rule.fill), (CALLOUT_RULE_W, tone_icon_ink(t, Tone::Warning)));
            assert_eq!(rule.rect[3], note.rect[3], "the rule runs the height of the note");
            assert_eq!(note.fill.a, 0.0, "no fill");
            assert_eq!(inside(&rt, "warn", "warn-title").text_color, Some(ink.fg));
            assert_eq!(body.text_color, Some(t.text()));
            assert!(body.wrap && body.rect[0] + body.rect[2] <= note.rect[0] + note.rect[2]);
            assert!(!note.focusable, "not interactive");
            let named = a11y(&rt, "warn");
            assert_eq!(named.as_ref().map(|n| (n["role"].clone(), n["name"].clone())), Some(("note".into(), "Careful".into())));
            assert_eq!(a11y(&rt, "note").map(|n| n["name"].clone()), Some("Note".into()), "no title: the tone's word");
            assert!(a11y(&rt, "warn-body").is_none() && a11y(&rt, "warn-title").is_none());
        }
    }
}
