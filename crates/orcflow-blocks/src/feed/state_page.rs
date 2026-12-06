//! StatePage: a whole page saying a place is empty, unavailable or failed.
//!
//! ```ignore
//! StatePage::empty("shots", "No screenshots").hint("Take one with ⌘⇧4.").action("Take one", f).build(t)
//! StatePage::unavailable("vault", "Signed out").hint("Sign in to see your files.").build(t)
//! StatePage::failed("feed", "Can't load the feed").hint("Check your connection.").on_retry(f).build(t)
//! ```
//!
//! The page fills the room its parent gives it (`grow`, full width) and centres the library's
//! state in it, a little above the middle: [`LIFT`] of room is left clear at its foot, the
//! same as [`EmptyState`] leaves itself, so the three kinds sit at one height.
//!
//! - [`empty`](StatePage::empty): an [`EmptyState`], a faint icon (default: a folder, or the
//!   [`icon`](StatePage::icon)) on a badge, the title and at most one hint line.
//! - [`unavailable`](StatePage::unavailable): an [`UnavailableState`] for a place that is there
//!   and not open to the person (signed out, locked): a lock, the title, the hint, a `status`.
//!   [`icon`](StatePage::icon) does not apply.
//! - [`failed`](StatePage::failed): an [`UnavailableState`] for a place that could not be
//!   loaded: a warning in the danger ink, the title, the hint, an `alert`. Its retry button
//!   ([`on_retry`](StatePage::on_retry)) reads "Try again" unless the
//!   [`action`](StatePage::action) names it.
//!
//! One action at most, the page's way out; for an unavailable or failed page it is the primary
//! button.
//!
//! **Accessibility**: as the library's states are: the state is one named element (a `group`
//! for empty, a `status` or `alert` for the others) named by the title and described by the
//! hint; the texts and the icon inside stay out of the tree, and the action is a named button.
//!
//! Keyed `<key>` (the state itself) with `<key>-action`, its parts as the library's states key
//! them (`-badge`, `-icon`, `-title`, `-hint`, `-detail`); the page around it is `<key>-page`.

use orcflow_ui::feedback::empty::{EmptyState, UnavailableReason, UnavailableState};
use orcflow_ui::foundations::{SPACE, Theme};
use orcflow_ui::icons;
use rune::{El, Icon, Tx, col};

/// The room the page leaves clear at its foot, so its state sits a little above the middle
/// (hex's 40 pt bottom pad on our scale: the same 32 pt as [`EmptyState`] keeps for itself).
pub const LIFT: f32 = SPACE.xxl;

/// What the page says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Empty,
    Unavailable,
    Failed,
}

/// A press, ready to hand to either of the library's states.
struct Action {
    label: String,
    to_empty: Box<dyn FnOnce(EmptyState) -> EmptyState>,
    to_unavailable: Box<dyn FnOnce(UnavailableState) -> UnavailableState>,
}

/// `StatePage::empty("shots", "No screenshots").hint("Take one.").action("Take one", f).build(t)`.
pub struct StatePage {
    key: String,
    kind: Kind,
    title: String,
    hint: Option<String>,
    icon: &'static Icon,
    action: Option<Action>,
}

impl StatePage {
    fn new(key: impl Into<String>, kind: Kind, title: impl Into<String>) -> Self {
        Self { key: key.into(), kind, title: title.into(), hint: None, icon: &icons::FOLDER, action: None }
    }

    /// A page with nothing to show yet.
    pub fn empty(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self::new(key, Kind::Empty, title)
    }

    /// A page that is there and not open to the person.
    pub fn unavailable(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self::new(key, Kind::Unavailable, title)
    }

    /// A page that could not be loaded.
    pub fn failed(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self::new(key, Kind::Failed, title)
    }

    /// One line under the title, muted. The state's description.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The glyph on an empty page's badge (default: a folder). Unavailable and failed pages
    /// keep the library's lock and warning.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = icon;
        self
    }

    /// The page's one button, named by `label`, running `f` on press.
    pub fn action<S: 'static>(mut self, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let label = label.into();
        let f = std::rc::Rc::new(f);
        let g = f.clone();
        let (a, b) = (label.clone(), label.clone());
        self.action = Some(Action {
            label,
            to_empty: Box::new(move |s| s.on_action(a, move |st: &mut S, tx: &mut Tx| f(st, tx))),
            to_unavailable: Box::new(move |s| s.on_action(b, move |st: &mut S, tx: &mut Tx| g(st, tx))),
        });
        self
    }

    /// The page's button as "Try again" (see `blocks.state.retry`), running `f` on press.
    pub fn on_retry<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action(orcflow_i18n::t!("blocks.state.retry").to_owned(), f)
    }

    /// The label of the page's button, if it has one.
    pub fn action_label(&self) -> Option<&str> {
        self.action.as_ref().map(|a| a.label.as_str())
    }

    pub fn build(self, t: Theme) -> El {
        let page = col().key(format!("{}-page", self.key)).w_full().grow(1.0).shrink();
        match self.kind {
            Kind::Empty => {
                let mut state = EmptyState::new(self.key, self.icon, self.title);
                if let Some(hint) = self.hint {
                    state = state.hint(hint);
                }
                if let Some(action) = self.action {
                    state = (action.to_empty)(state);
                }
                // The state keeps its own foot room.
                page.child(state.build(t))
            }
            Kind::Unavailable | Kind::Failed => {
                let reason = if self.kind == Kind::Failed { UnavailableReason::Failed } else { UnavailableReason::Locked };
                let mut state = UnavailableState::new(self.key, reason, self.title);
                if let Some(hint) = self.hint {
                    state = state.detail(hint);
                }
                if let Some(action) = self.action {
                    state = (action.to_unavailable)(state);
                }
                page.pb(LIFT).child(state.build(t))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orcflow_ui::elements::testing::{Mounted, a11y, both, click, info, mount};
    use orcflow_ui::foundations::Tone;

    const W: f32 = 400.0;
    const H: f32 = 320.0;

    fn boxed(page: StatePage, t: Theme<'static>) -> El {
        col().key("frame").size(W, H).child(page.build(t))
    }

    fn empty(t: Theme<'static>) -> El {
        boxed(
            StatePage::empty("p", "No screenshots")
                .hint("Take one with the shortcut.")
                .icon(&icons::CODE)
                .action("Take one", |s: &mut Mounted, _: &mut Tx| s.log.push("take")),
            t,
        )
    }

    fn bare(t: Theme<'static>) -> El {
        boxed(StatePage::empty("p", "Nothing here"), t)
    }

    fn unavailable(t: Theme<'static>) -> El {
        boxed(StatePage::unavailable("p", "Signed out").hint("Sign in to see your files."), t)
    }

    fn failed(t: Theme<'static>) -> El {
        boxed(
            StatePage::failed("p", "Can't load the feed").hint("Check your connection.").on_retry(|s: &mut Mounted, _: &mut Tx| s.log.push("retry")),
            t,
        )
    }

    fn renamed(t: Theme<'static>) -> El {
        boxed(StatePage::failed("p", "Offline").action("Reconnect", |s: &mut Mounted, _: &mut Tx| s.log.push("reconnect")), t)
    }

    type View = fn(Theme<'static>) -> El;

    #[test]
    fn blocks_state_page_fills_its_frame_and_sits_a_little_above_the_middle() {
        let views: [View; 4] = [empty, bare, unavailable, failed];
        for t in both() {
            for view in views {
                let rt = mount(t, view);
                let (frame, page, state) = (info(&rt, "frame"), info(&rt, "p-page"), info(&rt, "p"));
                assert_eq!((page.rect[2], page.rect[3]), (W, H), "the page fills its frame");
                assert!(state.rect[3] > 0.0);
                // The visible content: from the top of the first part to the bottom of the last.
                let keys: Vec<_> =
                    rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("p-") && k != "p-page")).collect();
                let top = keys.iter().map(|e| e.rect[1]).fold(f32::MAX, f32::min);
                let bottom = keys.iter().map(|e| e.rect[1] + e.rect[3]).fold(f32::MIN, f32::max);
                let middle = frame.rect[1] + frame.rect[3] / 2.0;
                let lift = middle - (top + bottom) / 2.0;
                assert!((lift - LIFT / 2.0).abs() < 1.0, "content centred LIFT/2 above the middle: {lift}");
            }
        }
    }

    #[test]
    fn blocks_state_page_each_kind_is_the_librarys_state_in_its_role_and_ink() {
        for t in both() {
            let e = mount(t, empty);
            let node = a11y(&e, "p").map(|n| (n["role"].clone(), n["name"].clone(), n["description"].clone()));
            assert_eq!(node, Some(("group".into(), "No screenshots".into(), "Take one with the shortcut.".into())));
            assert_eq!(info(&e, "p-badge").fill, t.k.c.layer_01);

            let u = mount(t, unavailable);
            let node = a11y(&u, "p").map(|n| (n["role"].clone(), n["name"].clone(), n["description"].clone()));
            assert_eq!(node, Some(("status".into(), "Signed out".into(), "Sign in to see your files.".into())));
            assert_eq!(info(&u, "p-icon").text_color, Some(t.k.c.icon_muted));

            let f = mount(t, failed);
            let node = a11y(&f, "p").map(|n| (n["role"].clone(), n["name"].clone(), n["description"].clone()));
            assert_eq!(node, Some(("alert".into(), "Can't load the feed".into(), "Check your connection.".into())));
            assert_eq!(info(&f, "p-icon").text_color, Some(t.tone(Tone::Danger).fg), "failed is in the danger ink");
            for part in ["icon", "title"] {
                assert!(a11y(&f, &format!("p-{part}")).is_none(), "{part} is out of the tree");
            }
        }
    }

    #[test]
    fn blocks_state_page_the_empty_icon_is_the_callers() {
        fn plain(t: Theme<'static>) -> El {
            boxed(StatePage::empty("p", "Nothing"), t)
        }
        let (a, b) = (mount(both()[0], empty), mount(both()[0], plain));
        let size = |rt: &rune::Runtime<Mounted>| {
            let i = info(rt, "p-icon");
            (i.rect[2], i.rect[3])
        };
        assert_eq!(size(&a), size(&b), "same badge glyph size either way");
        assert!(std::ptr::eq(StatePage::empty("p", "x").icon, &icons::FOLDER), "a folder by default");
        assert!(std::ptr::eq(StatePage::empty("p", "x").icon(&icons::CODE).icon, &icons::CODE));
    }

    #[test]
    fn blocks_state_page_action_is_one_named_button_keyed_after_the_page() {
        let mut rt = mount(both()[0], empty);
        let node = a11y(&rt, "p-action").map(|n| (n["role"].clone(), n["name"].clone()));
        assert_eq!(node, Some(("button".into(), "Take one".into())));
        click(&mut rt, "p-action");
        assert_eq!(rt.state.log, ["take"]);
        for view in [bare, unavailable] {
            let rt = mount(both()[0], view);
            assert!(a11y(&rt, "p-action").is_none(), "no action, no button");
        }
    }

    #[test]
    fn blocks_state_page_retry_reads_try_again_and_runs() {
        for t in both() {
            let mut rt = mount(t, failed);
            let node = a11y(&rt, "p-action").map(|n| (n["role"].clone(), n["name"].clone()));
            assert_eq!(node, Some(("button".into(), "Try again".into())));
            click(&mut rt, "p-action");
            assert_eq!(rt.state.log, ["retry"]);
        }
        assert_eq!(StatePage::failed("p", "x").on_retry(|_: &mut Mounted, _: &mut Tx| {}).action_label(), Some("Try again"));
        assert_eq!(StatePage::failed("p", "x").action_label(), None);
    }

    #[test]
    fn blocks_state_page_an_action_names_its_own_label_and_fires() {
        let mut rt = mount(both()[1], renamed);
        assert_eq!(a11y(&rt, "p-action").map(|n| n["name"].clone()), Some("Reconnect".into()));
        click(&mut rt, "p-action");
        assert_eq!(rt.state.log, ["reconnect"]);
    }
}
