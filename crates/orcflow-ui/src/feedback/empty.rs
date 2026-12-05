//! EmptyState and UnavailableState: what a page shows when it has nothing to show.
//!
//! - [`EmptyState`] (hex's `empty_state`): a 40 pt badge holding a faint 20 pt icon, a medium
//!   title, at most one hint line wrapped at the page's copy width (280 pt), all centred, and
//!   optionally the one button that fills the page. A `group` named by its title and described
//!   by its hint.
//! - [`UnavailableState`] (opencode's server-unavailable page): a centred frame with the icon
//!   of why ([`UnavailableReason`]), the reason as the title, a detail line, a primary action and
//!   an optional secondary one. A failure is an `alert`, a lock a `status`.
//!
//! The texts inside stay out of the accessibility tree; parts are keyed `<key>-badge`, `-icon`,
//! `-title`, `-hint` (`-detail`), `-action` and `-secondary` from the key the caller gives.

use rune::{Align, Color, El, Icon, Tx, col, el, icon, row};
use rune_kit::{Acts, Button, ButtonVariant};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use crate::icons;

/// The badge's side, and the glyph in it.
pub const BADGE: f32 = 40.0;
pub const BADGE_ICON: f32 = 20.0;
/// Between the badge and the title it leads, the title and its hint.
const BADGE_GAP: f32 = SPACE.md;
const COPY_GAP: f32 = SPACE.xs;
/// The hint to the button under it.
const ACTION_GAP: f32 = SPACE.md;
/// Room an empty state leaves clear at its foot, so it sits a little above the middle.
const LIFT: f32 = SPACE.xxl;
/// The widest an unavailable page's words run (28 em of body text).
pub const UNAVAILABLE_COPY_W: f32 = 448.0;
/// An unavailable page's icon: the badge's glyph size.
const UNAVAILABLE_ICON: f32 = BADGE_ICON;
/// An unavailable page's sides, and the room between its icon, copy and buttons.
const UNAVAILABLE_PX: f32 = SPACE.xl;
const UNAVAILABLE_GAP: f32 = SPACE.lg;
const UNAVAILABLE_COPY_GAP: f32 = SPACE.sm;
const UNAVAILABLE_ACTIONS_GAP: f32 = SPACE.sm;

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

    fn build(self, t: Theme, variant: ButtonVariant, key: String) -> El {
        self.acts.apply(Button::new(self.label).variant(variant).build(t.k), true).key(key)
    }
}

/// `EmptyState::new("no-shots", &icons::FOLDER, "No screenshots").hint("Take one with ⌘⇧4.")
/// .on_action("Take a screenshot", |s: &mut App, _| ..).build(t)`.
pub struct EmptyState {
    key: String,
    icon: &'static Icon,
    title: String,
    hint: Option<String>,
    action: Option<Act>,
}

impl EmptyState {
    pub fn new(key: impl Into<String>, icon: &'static Icon, title: impl Into<String>) -> Self {
        Self { key: key.into(), icon, title: title.into(), hint: None, action: None }
    }

    /// One line under the title, muted, wrapped at 280 pt. The group's description.
    pub fn hint(mut self, s: impl Into<String>) -> Self {
        self.hint = Some(s.into());
        self
    }

    /// The button that fills the page (neutral), named by `label`.
    pub fn on_action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(Act::new(label, f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;
        let badge = el()
            .key(part(&key, "badge"))
            .size(BADGE, BADGE)
            .mb(BADGE_GAP - COPY_GAP)
            .center()
            .radius(RADIUS.lg)
            .fill(c.layer_01)
            .a11y_hidden()
            .child(icon(self.icon, BADGE_ICON).key(part(&key, "icon")).color(c.icon_faint));
        let mut e = col()
            .key(key.clone())
            .role("group")
            .label(self.title.clone())
            .grow(1.0)
            .shrink()
            .center()
            .gap(COPY_GAP)
            .pb(LIFT)
            .child(badge)
            .child(t.typeset(TextRole::Strong, self.title).key(part(&key, "title")).a11y_hidden());
        if let Some(hint) = self.hint {
            e = e.description(hint.clone()).child(
                t.typeset(TextRole::Description, hint).key(part(&key, "hint")).wrap().max_w(t.metrics().copy_w).align(Align::Center).a11y_hidden(),
            );
        }
        if let Some(a) = self.action {
            e = e.child(a.build(t, ButtonVariant::Neutral, part(&key, "action")).mt(ACTION_GAP - COPY_GAP));
        }
        e
    }
}

/// Why a page is unavailable: it picks the icon, its ink and how it is announced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnavailableReason {
    /// It could not be reached or loaded: a warning in the danger ink, an `alert`.
    Failed,
    /// It is there, and the person has no access (signed out, a password): a lock, a `status`.
    Locked,
}

impl UnavailableReason {
    pub const ALL: [UnavailableReason; 2] = [UnavailableReason::Failed, UnavailableReason::Locked];

    pub fn icon(self) -> &'static Icon {
        match self {
            UnavailableReason::Failed => &icons::WARNING,
            UnavailableReason::Locked => &icons::LOCK,
        }
    }

    pub fn ink(self, t: Theme) -> Color {
        match self {
            UnavailableReason::Failed => t.tone(Tone::Danger).fg,
            UnavailableReason::Locked => t.k.c.icon_muted,
        }
    }

    pub fn role(self) -> &'static str {
        match self {
            UnavailableReason::Failed => "alert",
            UnavailableReason::Locked => "status",
        }
    }
}

/// `UnavailableState::new("server", UnavailableReason::Failed, "Can't reach the server")
/// .detail("Check that it is running.").on_action("Retry", f).on_secondary("Close tab", g).build(t)`.
pub struct UnavailableState {
    key: String,
    reason: UnavailableReason,
    title: String,
    detail: Option<String>,
    action: Option<Act>,
    secondary: Option<Act>,
}

impl UnavailableState {
    pub fn new(key: impl Into<String>, reason: UnavailableReason, title: impl Into<String>) -> Self {
        Self { key: key.into(), reason, title: title.into(), detail: None, action: None, secondary: None }
    }

    /// One line under the title, muted, wrapped. The frame's description.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }

    /// The primary button (the way to recover), named by `label`.
    pub fn on_action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(Act::new(label, f));
        self
    }

    /// A second, neutral button beside it ("Close tab").
    pub fn on_secondary<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.secondary = Some(Act::new(label, f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut copy = col().key(part(&key, "copy")).items_center().gap(UNAVAILABLE_COPY_GAP).child(
            t.typeset(TextRole::Title, self.title.clone())
                .key(part(&key, "title"))
                .max_w(UNAVAILABLE_COPY_W)
                .wrap()
                .align(Align::Center)
                .a11y_hidden(),
        );
        let mut e = col()
            .key(key.clone())
            .role(self.reason.role())
            .label(self.title)
            .grow(1.0)
            .shrink()
            .px(UNAVAILABLE_PX)
            .items_center()
            .justify_center()
            .gap(UNAVAILABLE_GAP)
            .child(icon(self.reason.icon(), UNAVAILABLE_ICON).key(part(&key, "icon")).color(self.reason.ink(t)).a11y_hidden());
        if let Some(d) = self.detail {
            e = e.description(d.clone());
            copy = copy.child(
                t.typeset(TextRole::Body, d)
                    .key(part(&key, "detail"))
                    .color(t.muted())
                    .max_w(UNAVAILABLE_COPY_W)
                    .wrap()
                    .align(Align::Center)
                    .a11y_hidden(),
            );
        }
        e = e.child(copy);
        if self.action.is_some() || self.secondary.is_some() {
            let mut actions = row().key(part(&key, "actions")).gap(UNAVAILABLE_ACTIONS_GAP).center_y();
            if let Some(a) = self.action {
                actions = actions.child(a.build(t, ButtonVariant::Submit, part(&key, "action")));
            }
            if let Some(a) = self.secondary {
                actions = actions.child(a.build(t, ButtonVariant::Neutral, part(&key, "secondary")));
            }
            e = e.child(actions);
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    const LONG: &str = "Pictures you take with the shortcut land here, and stay until you delete them from the list.";

    fn empties(t: Theme<'static>) -> El {
        col()
            .w(480.0)
            .child(EmptyState::new("bare", &icons::FOLDER, "Nothing here").build(t))
            .child(EmptyState::new("hinted", &icons::FOLDER, "No screenshots").hint(LONG).build(t))
            .child(
                EmptyState::new("acted", &icons::FOLDER, "No folders")
                    .hint("Add one to begin.")
                    .on_action("Add folder", |s: &mut Mounted, _: &mut Tx| s.log.push("add"))
                    .build(t),
            )
    }

    #[test]
    fn feedback_empty_state_badge_holds_a_faint_icon_on_layer_01() {
        for t in both() {
            let rt = mount(t, empties);
            let (badge, glyph) = (info(&rt, "hinted-badge"), info(&rt, "hinted-icon"));
            assert_eq!((badge.rect[2], badge.rect[3], badge.radius, badge.fill), (BADGE, BADGE, RADIUS.lg, t.k.c.layer_01));
            assert_eq!((glyph.rect[2], glyph.rect[3]), (BADGE_ICON, BADGE_ICON));
            assert_eq!(glyph.text_color, Some(t.k.c.icon_faint));
            let title = info(&rt, "hinted-title");
            assert_eq!(title.text_color, Some(t.text()));
            assert!(title.rect[1] > badge.rect[1] + badge.rect[3], "the title is under the badge");
            let centre = |r: [f32; 4]| r[0] + r[2] / 2.0;
            assert!((centre(title.rect) - centre(badge.rect)).abs() < 0.5, "centred on the badge");
        }
    }

    #[test]
    fn feedback_empty_state_is_a_group_named_by_its_title_and_described_by_its_hint() {
        let rt = mount(both()[0], empties);
        let node = a11y(&rt, "hinted").map(|n| (n["role"].clone(), n["name"].clone(), n["description"].clone()));
        assert_eq!(node, Some(("group".into(), "No screenshots".into(), LONG.into())));
        assert!(a11y(&rt, "bare").is_some_and(|n| n.get("description").is_none()), "no hint, no description");
        let tree = a11y(&rt, "hinted").map(|n| n.to_string()).unwrap_or_default();
        assert_eq!(tree.matches("No screenshots").count(), 1, "{tree}");
        for part in ["badge", "icon", "title", "hint"] {
            assert!(a11y(&rt, &format!("hinted-{part}")).is_none(), "{part} is out of the tree");
        }
    }

    #[test]
    fn feedback_empty_state_hint_wraps_at_its_width() {
        let t = both()[0];
        let rt = mount(t, empties);
        let (hint, short) = (info(&rt, "hinted-hint"), info(&rt, "acted-hint"));
        assert!(hint.wrap);
        assert!(hint.rect[2] <= t.metrics().copy_w, "no wider than {}: {}", t.metrics().copy_w, hint.rect[2]);
        assert!(hint.rect[3] > short.rect[3] * 1.5, "a long hint takes several lines");
        assert!(short.rect[2] < t.metrics().copy_w, "a short one keeps its own width");
        assert_eq!(hint.text_style.map(|s| s.size), Some(t.font(TextRole::Description).size));
    }

    #[test]
    fn feedback_empty_state_action_is_one_named_button() {
        let mut rt = mount(both()[0], empties);
        assert!(a11y(&rt, "bare-action").is_none() && a11y(&rt, "hinted-action").is_none());
        let node = a11y(&rt, "acted-action").map(|n| (n["role"].clone(), n["name"].clone()));
        assert_eq!(node, Some(("button".into(), "Add folder".into())));
        click(&mut rt, "acted-action");
        assert_eq!(rt.state.log, ["add"]);
        let (action, hint) = (info(&rt, "acted-action"), info(&rt, "acted-hint"));
        assert!(action.rect[1] > hint.rect[1] + hint.rect[3], "the button is under the hint");
    }

    fn unavailable(t: Theme<'static>) -> El {
        col()
            .w(480.0)
            .child(
                UnavailableState::new("failed", UnavailableReason::Failed, "Can't reach the server")
                    .detail("Check that it is running, then try again.")
                    .on_action("Retry", |s: &mut Mounted, _: &mut Tx| s.log.push("retry"))
                    .on_secondary("Close tab", |s: &mut Mounted, _: &mut Tx| s.log.push("close"))
                    .build(t),
            )
            .child(UnavailableState::new("locked", UnavailableReason::Locked, "Signed out").build(t))
    }

    #[test]
    fn feedback_unavailable_reason_picks_role_icon_and_ink() {
        for t in both() {
            let rt = mount(t, unavailable);
            let role = |k: &str| a11y(&rt, k).map(|n| (n["role"].clone(), n["name"].clone()));
            assert_eq!(role("failed"), Some(("alert".into(), "Can't reach the server".into())));
            assert_eq!(role("locked"), Some(("status".into(), "Signed out".into())));
            assert_eq!(inside(&rt, "failed", "failed-icon").text_color, Some(t.tone(Tone::Danger).fg));
            assert_eq!(inside(&rt, "locked", "locked-icon").text_color, Some(t.k.c.icon_muted));
            assert_eq!(inside(&rt, "failed", "failed-icon").rect[2], UNAVAILABLE_ICON);
        }
        assert!(std::ptr::eq(UnavailableReason::Failed.icon(), &icons::WARNING));
        assert!(std::ptr::eq(UnavailableReason::Locked.icon(), &icons::LOCK));
    }

    #[test]
    fn feedback_unavailable_describes_itself_and_hides_its_texts() {
        let rt = mount(both()[0], unavailable);
        let node = a11y(&rt, "failed").map(|n| n["description"].clone());
        assert_eq!(node, Some("Check that it is running, then try again.".into()));
        for part in ["icon", "title", "detail"] {
            assert!(a11y(&rt, &format!("failed-{part}")).is_none(), "{part} is out of the tree");
        }
        let (title, detail) = (info(&rt, "failed-title"), info(&rt, "failed-detail"));
        assert_eq!((title.text_color, detail.text_color), (Some(both()[0].text()), Some(both()[0].muted())));
        assert!(detail.rect[2] <= UNAVAILABLE_COPY_W);
    }

    #[test]
    fn feedback_unavailable_actions_fire_and_are_optional() {
        let mut rt = mount(both()[0], unavailable);
        let names = |k: &str| a11y(&rt, k).map(|n| n["name"].clone());
        assert_eq!((names("failed-action"), names("failed-secondary")), (Some("Retry".into()), Some("Close tab".into())));
        assert!(a11y(&rt, "locked-action").is_none() && a11y(&rt, "locked-secondary").is_none() && a11y(&rt, "locked-actions").is_none());
        click(&mut rt, "failed-secondary");
        click(&mut rt, "failed-action");
        assert_eq!(rt.state.log, ["close", "retry"]);
        let (a, b) = (info(&rt, "failed-action"), info(&rt, "failed-secondary"));
        assert!(a.rect[0] < b.rect[0], "primary first");
    }
}
