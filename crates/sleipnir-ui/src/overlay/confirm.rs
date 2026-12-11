//! ConfirmDialog, InlineConfirm and CapsuleConfirm: asking before something is done.
//!
//! - [`ConfirmDialog`]: a [`Modal`] over a [`DialogPanel`] at [`DialogSize::Normal`], fitting its
//!   content. The title is the question, the optional detail says what follows, the footer has
//!   Cancel then the confirming button, the one primary button of the surface. Escape and a
//!   press outside are Cancel. With `.danger("Delete")` the confirming button is the Danger one,
//!   the card reads as an `alertdialog`, and keyboard focus starts on Cancel, so a stray Return
//!   keeps things as they were; otherwise focus starts on the confirming button. Parts:
//!   `<key>-cancel`, `<key>-confirm`, and the panel's and modal's own.
//! - [`InlineConfirm`]: the two-step destructive action for a row of controls. At rest it is
//!   one quiet button (`<key>-arm`); armed it is the Danger button (`<key>-confirm`) with Cancel
//!   (`<key>-cancel`) after it, and focus moves to Cancel. The Danger button takes the quiet
//!   button's leading edge, so the row does not shift under the pointer that just pressed; only
//!   what follows the row moves, by Cancel's width. Cancel puts focus back on the quiet button.
//! - [`CapsuleConfirm`]: hex's capsule question: the title and its detail on one text rail over
//!   two equal-width buttons, Keep (neutral, `<key>-keep`) and the Danger action (`<key>-act`),
//!   inset so their corners are concentric with the capsule's.
//!
//! Which of them is shown is the app's: it builds a confirmation while one is asked, and closes
//! it from the callbacks.

use rune::{El, SpringPair, Transition, Tx, col, row};
use rune_kit::{Button, ButtonVariant};

use super::dialog::DialogPanel;
use super::modal::{Callback, DEFAULT_WINDOW, Modal};
use crate::dialog::DialogSize;
use crate::focus::FocusExt;
use crate::foundations::radius::{CAPSULE_ROW_INSET, inner};
use crate::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme, motion};
use crate::widgets::Fit;

/// A capsule's width: two buttons and a short question.
pub const CAPSULE_W: f32 = 252.0;
/// A capsule's text rail: the capsule's row inset and its row's own, which is a card edge.
const CAPSULE_RAIL: f32 = SPACE.lg;
/// The room over a capsule's copy.
const CAPSULE_TOP: f32 = SPACE.md;
/// The title to its detail.
const LINE_GAP: f32 = SPACE.xxs;
/// The copy to its buttons.
const COPY_GAP: f32 = SPACE.md;
/// Between the buttons of a pair.
const PAIR_GAP: f32 = SPACE.sm;
const _: () = assert!(inner(RADIUS.capsule, CAPSULE_ROW_INSET) == RADIUS.lg);

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// A kit button as the library draws one: named by its label, hover at once, our focus ring.
fn button(t: Theme, key: String, label: String, variant: ButtonVariant) -> El {
    Button::new(label).variant(variant).build(t.k).key(key).hover_motion(motion::INSTANT, motion::INSTANT).focus_default(t.p)
}

/// `button` with a handler on press, when there is one.
fn pressed(e: El, on: &Option<Callback>) -> El {
    match on {
        Some(cb) => cb.on_press(e),
        None => e,
    }
}

/// `ConfirmDialog::new("delete", "Delete this capture?").detail("It can't be brought back.")
/// .danger("Delete").on_confirm(|s: &mut App, _| ..).on_cancel(|s: &mut App, _| ..).build(t, layer)`.
pub struct ConfirmDialog {
    key: String,
    title: String,
    detail: Option<String>,
    confirm_label: Option<String>,
    danger: Option<String>,
    cancel_label: Option<String>,
    confirm: Option<Callback>,
    cancel: Option<Callback>,
    window: [f32; 2],
}

impl ConfirmDialog {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            detail: None,
            confirm_label: None,
            danger: None,
            cancel_label: None,
            confirm: None,
            cancel: None,
            window: DEFAULT_WINDOW,
        }
    }

    /// A muted line under the question: what happens next. The dialog's description.
    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }

    /// The confirming button's words (default "Confirm"). Ignored with [`ConfirmDialog::danger`].
    pub fn confirm_label(mut self, s: impl Into<String>) -> Self {
        self.confirm_label = Some(s.into());
        self
    }

    /// Makes it the destructive kind: the confirming button, named `label`, is the Danger one,
    /// the card is an `alertdialog`, and focus starts on Cancel.
    pub fn danger(mut self, label: impl Into<String>) -> Self {
        self.danger = Some(label.into());
        self
    }

    /// The cancelling button's words (default "Cancel").
    pub fn cancel_label(mut self, s: impl Into<String>) -> Self {
        self.cancel_label = Some(s.into());
        self
    }

    pub fn on_confirm<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.confirm = Some(Callback::new(f));
        self
    }

    /// Cancel, Escape and a press outside the card. Without it the dialog can't be dismissed
    /// but by confirming.
    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.cancel = Some(Callback::new(f));
        self
    }

    /// The window the card clamps to (default [`DEFAULT_WINDOW`]).
    pub fn window(mut self, window: [f32; 2]) -> Self {
        self.window = window;
        self
    }

    /// The card on its own, without scrim or modal: what the gallery shows in place. Give it a
    /// `.w(..)`.
    pub fn panel(&self, t: Theme) -> El {
        let danger = self.danger.is_some();
        let cancel_label = self.cancel_label.clone().unwrap_or_else(|| sleipnir_i18n::t!("overlay.cancel").to_owned());
        let confirm_label = match (&self.danger, &self.confirm_label) {
            (Some(label), _) | (None, Some(label)) => label.clone(),
            (None, None) => sleipnir_i18n::t!("overlay.confirm").to_owned(),
        };
        let cancel = button(t, part(&self.key, "cancel"), cancel_label, ButtonVariant::Neutral);
        let variant = if danger { ButtonVariant::Danger } else { ButtonVariant::Submit };
        let confirm = button(t, part(&self.key, "confirm"), confirm_label, variant);
        // The safe answer holds focus when the other is destructive, and Return presses only
        // an answer that isn't.
        let (cancel, confirm) = if danger { (cancel.autofocus(), confirm) } else { (cancel, confirm.autofocus().default_button()) };
        let mut panel = DialogPanel::new(self.key.clone(), self.title.clone())
            .alert(danger)
            .footer(vec![pressed(cancel, &self.cancel), pressed(confirm, &self.confirm)]);
        if let Some(d) = &self.detail {
            panel = panel.description(d.clone());
        }
        panel.build(t)
    }

    pub fn build(self, t: Theme, layer: &mut Vec<El>) {
        let card = self.panel(t);
        Modal::new(self.key, card).size(DialogSize::Normal).fit(Fit::Content).window(self.window).on_close_with(self.cancel).build(t, layer);
    }
}

/// A button entering and leaving by the swap tokens, for a control that takes another's place.
fn swapped(e: El) -> El {
    e.transition(Transition::opacity().springs(SpringPair::new(motion::SWAP_IN, motion::SWAP_OUT)))
}

/// `InlineConfirm::new("clear", "Clear history…").armed(s.armed).confirm_label("Clear history")
/// .on_arm(|s: &mut App, _| s.armed = true).on_confirm(..).on_cancel(|s: &mut App, _| s.armed = false)
/// .build(t)`.
///
/// `armed` is the app's; `on_arm` and `on_cancel` set it, and this moves focus (to Cancel when
/// armed, back to the quiet button on cancel) in the same change.
pub struct InlineConfirm {
    key: String,
    label: String,
    armed: bool,
    confirm_label: Option<String>,
    cancel_label: Option<String>,
    arm: Option<Callback>,
    confirm: Option<Callback>,
    cancel: Option<Callback>,
}

impl InlineConfirm {
    /// `label` is the quiet button's words, usually ending in "…" (it asks again).
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), armed: false, confirm_label: None, cancel_label: None, arm: None, confirm: None, cancel: None }
    }

    pub fn armed(mut self, armed: bool) -> Self {
        self.armed = armed;
        self
    }

    /// The Danger button's words: the action, plainly (default: the label without its "…").
    pub fn confirm_label(mut self, s: impl Into<String>) -> Self {
        self.confirm_label = Some(s.into());
        self
    }

    /// The Cancel button's words (default "Cancel").
    pub fn cancel_label(mut self, s: impl Into<String>) -> Self {
        self.cancel_label = Some(s.into());
        self
    }

    /// The quiet button was pressed: arm it. Focus moves to Cancel.
    pub fn on_arm<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let cancel = part(&self.key, "cancel");
        self.arm = Some(Callback::new(move |s: &mut S, tx: &mut Tx| {
            f(s, tx);
            let ring = tx.focus_visible();
            tx.focus(cancel.clone(), ring);
        }));
        self
    }

    pub fn on_confirm<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.confirm = Some(Callback::new(f));
        self
    }

    /// Cancel was pressed: disarm it. Focus goes back to the quiet button.
    pub fn on_cancel<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let arm = part(&self.key, "arm");
        self.cancel = Some(Callback::new(move |s: &mut S, tx: &mut Tx| {
            f(s, tx);
            let ring = tx.focus_visible();
            tx.focus(arm.clone(), ring);
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let root = row().key(key.clone()).gap(SPACE.sm).center_y();
        if !self.armed {
            let arm = button(t, part(&key, "arm"), self.label, ButtonVariant::Ghost);
            return root.child(swapped(pressed(arm, &self.arm)));
        }
        let confirm_label = self.confirm_label.unwrap_or_else(|| self.label.trim_end_matches(['…', '.']).trim_end().to_owned());
        let cancel_label = self.cancel_label.unwrap_or_else(|| sleipnir_i18n::t!("overlay.cancel").to_owned());
        let confirm = button(t, part(&key, "confirm"), confirm_label, ButtonVariant::Danger);
        let cancel = button(t, part(&key, "cancel"), cancel_label, ButtonVariant::Neutral);
        root.child(swapped(pressed(confirm, &self.confirm))).child(swapped(pressed(cancel, &self.cancel)))
    }
}

/// `CapsuleConfirm::new("quit", "Stop recording?").detail("Unsaved takes are lost.")
/// .keep_label("Keep recording").action_label("Stop").on_keep(..).on_act(..).build(t)`.
///
/// The capsule is its own surface (14 corners, the floating elevation), `CAPSULE_W` wide. Its
/// copy sits on a 16 rail; its buttons sit 6 in from the capsule's edge, so their corners (8)
/// are concentric with it. Read as an `alertdialog` named by the title and described by the
/// detail; neither text is read twice.
pub struct CapsuleConfirm {
    key: String,
    title: String,
    detail: Option<String>,
    keep_label: Option<String>,
    action_label: Option<String>,
    keep: Option<Callback>,
    act: Option<Callback>,
}

impl CapsuleConfirm {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), detail: None, keep_label: None, action_label: None, keep: None, act: None }
    }

    pub fn detail(mut self, s: impl Into<String>) -> Self {
        self.detail = Some(s.into());
        self
    }

    /// The neutral button's words (default "Keep").
    pub fn keep_label(mut self, s: impl Into<String>) -> Self {
        self.keep_label = Some(s.into());
        self
    }

    /// The Danger button's words (default "Delete").
    pub fn action_label(mut self, s: impl Into<String>) -> Self {
        self.action_label = Some(s.into());
        self
    }

    pub fn on_keep<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.keep = Some(Callback::new(f));
        self
    }

    pub fn on_act<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.act = Some(Callback::new(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let choice = |name: &str, label: String, variant: ButtonVariant, on: &Option<Callback>| {
            let b = button(t, part(&key, name), label, variant).radius(inner(RADIUS.capsule, CAPSULE_ROW_INSET)).grow(1.0).shrink().min_w(0.0);
            pressed(b, on)
        };
        let keep_label = self.keep_label.unwrap_or_else(|| sleipnir_i18n::t!("overlay.keep").to_owned());
        let action_label = self.action_label.unwrap_or_else(|| sleipnir_i18n::t!("overlay.delete").to_owned());
        let mut copy = col()
            .key(part(&key, "copy"))
            .px(CAPSULE_RAIL - CAPSULE_ROW_INSET)
            .gap(LINE_GAP)
            .child(t.typeset(TextRole::Strong, self.title.clone()).key(part(&key, "title")).wrap().w_full().a11y_hidden());
        if let Some(d) = &self.detail {
            copy = copy.child(t.typeset(TextRole::Description, d.clone()).key(part(&key, "detail")).wrap().w_full().a11y_hidden());
        }
        let actions = row()
            .key(part(&key, "actions"))
            .w_full()
            .gap(PAIR_GAP)
            .child(choice("keep", keep_label, ButtonVariant::Neutral, &self.keep))
            .child(choice("act", action_label, ButtonVariant::Danger, &self.act));
        let mut capsule = col()
            .key(key)
            .role("alertdialog")
            .label(self.title)
            .w(CAPSULE_W)
            .padding(CAPSULE_ROW_INSET)
            .pt(CAPSULE_TOP)
            .gap(COPY_GAP)
            .radius(RADIUS.capsule)
            .fill(t.k.c.bg_base)
            .border(t.hair, t.border())
            .child(copy)
            .child(actions);
        if let Some(d) = self.detail {
            capsule = capsule.description(d);
        }
        t.elevate(capsule, Elevation::Floating)
    }
}

#[cfg(test)]
mod tests {
    use rune::{Key, KeyEvent, Mods, Runtime, el};

    use super::*;
    use crate::elements::testing::{Layered, Mounted, a11y, both, click, info, inside, mount, mount_layered};

    const WIN: [f32; 2] = [480.0, 360.0];

    fn log(name: &'static str) -> impl Fn(&mut Layered, &mut Tx) {
        move |s, _| s.log.push(name)
    }

    fn plain(s: &Layered, layer: &mut Vec<El>) -> El {
        if s.open {
            ConfirmDialog::new("c", "Replace the file?")
                .detail("The old one moves to the bin.")
                .confirm_label("Replace")
                .window(WIN)
                .on_confirm(log("confirm"))
                .on_cancel(|s: &mut Layered, _: &mut Tx| {
                    s.log.push("cancel");
                    s.open = false;
                })
                .build(s.t, layer);
        }
        el().key("page").size(40.0, 40.0)
    }

    fn danger(s: &Layered, layer: &mut Vec<El>) -> El {
        if s.open {
            ConfirmDialog::new("c", "Delete this capture?")
                .detail("It can't be brought back.")
                .danger("Delete")
                .window(WIN)
                .on_confirm(log("confirm"))
                .on_cancel(log("cancel"))
                .build(s.t, layer);
        }
        el().key("page").size(40.0, 40.0)
    }

    fn press(rt: &mut Runtime<Layered>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn focused(rt: &Runtime<Layered>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }

    fn named(rt: &Runtime<Layered>, key: &str) -> (String, String) {
        let n = a11y(rt, key).unwrap_or_default();
        (n["role"].as_str().unwrap_or_default().to_owned(), n["name"].as_str().unwrap_or_default().to_owned())
    }

    #[test]
    fn overlay_confirm_dialog_asks_with_cancel_then_the_confirming_button() {
        for t in both() {
            let rt = mount_layered(t, plain);
            let card = a11y(&rt, "c").unwrap_or_default();
            assert_eq!((card["role"].clone(), card["name"].clone()), ("dialog".into(), "Replace the file?".into()));
            assert_eq!(card["description"], "The old one moves to the bin.");
            assert_eq!(named(&rt, "c-cancel"), ("button".into(), "Cancel".into()));
            assert_eq!(named(&rt, "c-confirm"), ("default-button".into(), "Replace".into()), "the one Return presses");
            let (cancel, confirm) = (info(&rt, "c-cancel"), info(&rt, "c-confirm"));
            assert!(cancel.rect[0] < confirm.rect[0], "Cancel first, the confirming button last");
            let panel = info(&rt, "c");
            assert_eq!(panel.rect[2], DialogSize::Normal.width(WIN[0]), "Normal width");
            assert!(panel.rect[3] < DialogSize::Normal.height(WIN[1]), "it fits its content");
            assert!(a11y(&rt, "c-close").is_none(), "Cancel is the way out, no cross");
        }
    }

    #[test]
    fn overlay_confirm_dialog_default_words_come_from_the_catalogue() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            ConfirmDialog::new("c", "Sure?").window(WIN).build(s.t, layer);
            el().key("page")
        }
        let rt = mount_layered(both()[0], view);
        assert_eq!(named(&rt, "c-cancel").1, "Cancel");
        assert_eq!(named(&rt, "c-confirm").1, "Confirm");
    }

    #[test]
    fn overlay_confirm_dialog_buttons_fire_their_callbacks() {
        let mut rt = mount_layered(both()[0], plain);
        click(&mut rt, "c-confirm");
        assert_eq!(rt.state.log, ["confirm"]);
        click(&mut rt, "c-cancel");
        assert_eq!(rt.state.log, ["confirm", "cancel"]);
        assert!(!rt.state.open, "the app closed it");
    }

    #[test]
    fn overlay_confirm_dialog_escape_and_a_press_outside_cancel() {
        let mut rt = mount_layered(both()[0], danger);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.log, ["cancel"]);
        rt.pointer_down(4.0, 4.0);
        rt.pointer_up(4.0, 4.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["cancel", "cancel"], "a press on the scrim cancels too");
        let r = info(&rt, "c").rect;
        let (x, y) = (r[0] + SPACE.xs, r[1] + SPACE.xs);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.log.len(), 2, "a press inside the card does not");
    }

    #[test]
    fn overlay_confirm_dialog_danger_is_an_alertdialog_with_focus_on_cancel_and_no_default_button() {
        for t in both() {
            let mut rt = mount_layered(t, danger);
            assert_eq!(named(&rt, "c").0, "alert-dialog");
            assert_eq!(named(&rt, "c-confirm").1, "Delete");
            assert_eq!(focused(&rt).as_deref(), Some("c-cancel"));
            press(&mut rt, Key::Enter);
            assert!(rt.state.log.is_empty(), "Return never answers a destructive question");
            press(&mut rt, Key::Text(" ".into()));
            assert_eq!(rt.state.log, ["cancel"], "Space presses the focused Cancel");
            let mut ask = mount_layered(t, plain);
            assert_eq!(named(&ask, "c").0, "dialog");
            assert_eq!(focused(&ask).as_deref(), Some("c-confirm"), "a plain confirmation starts on its action");
            press(&mut ask, Key::Enter);
            assert_eq!(ask.state.log, ["confirm"], "Return presses a plain confirmation's action");
        }
    }

    #[test]
    fn overlay_confirm_dialog_danger_button_differs_from_the_primary() {
        let (a, b) = (mount_layered(both()[0], plain), mount_layered(both()[0], danger));
        assert_ne!(info(&a, "c-confirm").fill, info(&b, "c-confirm").fill, "the danger variant is not the primary one");
    }

    #[test]
    fn overlay_confirm_dialog_traps_tab_inside_the_card() {
        let mut rt = mount_layered(both()[0], danger);
        for _ in 0..4 {
            press(&mut rt, Key::Tab);
            let key = focused(&rt).unwrap_or_default();
            assert!(key.starts_with("c-"), "focus stays in the card: {key}");
        }
    }

    // --- InlineConfirm ---

    fn inline(s: &Layered, _: &mut Vec<El>) -> El {
        rune::row().gap(SPACE.sm).child(el().key("before").size(40.0, 28.0)).child(
            InlineConfirm::new("del", "Delete…")
                .armed(s.open)
                .on_arm(|s: &mut Layered, _: &mut Tx| {
                    s.open = true;
                    s.log.push("arm");
                })
                .on_confirm(|s: &mut Layered, _: &mut Tx| {
                    s.open = false;
                    s.log.push("confirm");
                })
                .on_cancel(|s: &mut Layered, _: &mut Tx| {
                    s.open = false;
                    s.log.push("cancel");
                })
                .build(s.t),
        )
    }

    fn at_rest(t: Theme<'static>) -> Runtime<Layered> {
        let mut rt = mount_layered(t, inline);
        rt.update(|s, _| s.open = false);
        rt.frame(1.0);
        rt
    }

    fn present(rt: &Runtime<Layered>, key: &str) -> bool {
        rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    #[test]
    fn overlay_inline_confirm_at_rest_is_one_quiet_button() {
        for t in both() {
            let rt = at_rest(t);
            assert_eq!(named(&rt, "del-arm"), ("button".into(), "Delete…".into()));
            assert!(!present(&rt, "del-confirm") && !present(&rt, "del-cancel"));
        }
    }

    #[test]
    fn overlay_inline_confirm_arms_in_place_and_focus_moves_to_cancel() {
        for t in both() {
            let mut rt = at_rest(t);
            let rest = info(&rt, "del-arm").rect;
            click(&mut rt, "del-arm");
            rt.frame(1.0);
            assert_eq!(rt.state.log, ["arm"]);
            assert!(!present(&rt, "del-arm"), "the quiet button gives way");
            assert_eq!(named(&rt, "del-confirm"), ("button".into(), "Delete".into()), "the label without its ellipsis");
            assert_eq!(named(&rt, "del-cancel"), ("button".into(), "Cancel".into()));
            let (confirm, cancel) = (info(&rt, "del-confirm"), info(&rt, "del-cancel"));
            assert_eq!(confirm.rect[0], rest[0], "the Danger button starts where the quiet one did");
            assert!(cancel.rect[0] > confirm.rect[0] + confirm.rect[2]);
            assert_eq!(info(&rt, "before").rect[0], 0.0, "what comes before does not move");
            assert_eq!(focused(&rt).as_deref(), Some("del-cancel"));
        }
    }

    #[test]
    fn overlay_inline_confirm_confirm_and_cancel_fire_and_cancel_returns_focus() {
        let mut rt = at_rest(both()[0]);
        click(&mut rt, "del-arm");
        rt.frame(1.0);
        click(&mut rt, "del-cancel");
        rt.frame(1.0);
        assert_eq!(rt.state.log, ["arm", "cancel"]);
        assert_eq!(focused(&rt).as_deref(), Some("del-arm"), "focus goes back to the quiet button");
        click(&mut rt, "del-arm");
        rt.frame(1.0);
        click(&mut rt, "del-confirm");
        assert_eq!(rt.state.log, ["arm", "cancel", "arm", "confirm"]);
    }

    #[test]
    fn overlay_inline_confirm_armed_confirm_is_the_danger_variant() {
        let mut rt = at_rest(both()[0]);
        click(&mut rt, "del-arm");
        rt.frame(1.0);
        let look = |key: &str| {
            let path = info(&rt, key).path;
            let skin = |e: &rune::ElementInfo| format!("{:?}{:?}{:?}", e.fill, e.border_color, e.text_color);
            rt.elements().iter().filter(|e| e.path.starts_with(&path)).map(skin).collect::<String>()
        };
        assert_ne!(look("del-confirm"), look("del-cancel"), "Danger is not Cancel's neutral");
    }

    // --- CapsuleConfirm ---

    fn capsule(t: Theme<'static>) -> El {
        CapsuleConfirm::new("cap", "Stop recording?")
            .detail("Unsaved takes are lost.")
            .keep_label("Keep recording")
            .action_label("Stop")
            .on_keep(|s: &mut Mounted, _: &mut Tx| s.log.push("keep"))
            .on_act(|s: &mut Mounted, _: &mut Tx| s.log.push("act"))
            .build(t)
    }

    #[test]
    fn overlay_capsule_confirm_is_an_alert_dialog_named_by_its_title() {
        for t in both() {
            let rt = mount(t, capsule);
            let node = a11y(&rt, "cap").unwrap_or_default();
            assert_eq!((node["role"].clone(), node["name"].clone()), ("alert-dialog".into(), "Stop recording?".into()));
            assert_eq!(node["description"], "Unsaved takes are lost.");
            assert_eq!(node.to_string().matches("Stop recording?").count(), 1, "the title once");
            assert!(a11y(&rt, "cap-title").is_none() && a11y(&rt, "cap-detail").is_none());
            let panel = info(&rt, "cap");
            assert_eq!((panel.rect[2], panel.radius, panel.fill), (CAPSULE_W, RADIUS.capsule, t.k.c.bg_base));
        }
    }

    #[test]
    fn overlay_capsule_confirm_buttons_are_equal_width_and_concentric() {
        for t in both() {
            let rt = mount(t, capsule);
            let (panel, keep, act) = (info(&rt, "cap"), info(&rt, "cap-keep"), info(&rt, "cap-act"));
            assert!((keep.rect[2] - act.rect[2]).abs() < 0.01, "equal widths: {} and {}", keep.rect[2], act.rect[2]);
            assert_eq!((keep.radius, act.radius), (RADIUS.lg, RADIUS.lg), "14 less the 6 inset");
            let right = panel.rect[0] + panel.rect[2];
            assert!((keep.rect[0] - panel.rect[0] - CAPSULE_ROW_INSET).abs() < 0.01, "6 in from the left edge");
            assert!((right - act.rect[0] - act.rect[2] - CAPSULE_ROW_INSET).abs() < 0.01, "6 in from the right edge");
            assert!(keep.rect[0] < act.rect[0], "Keep first");
            let title = inside(&rt, "cap", "cap-title");
            assert_eq!(title.rect[0] - panel.rect[0], CAPSULE_RAIL, "the copy is on the 16 rail");
            assert_eq!(title.text_color, Some(t.text()));
            assert_eq!(inside(&rt, "cap", "cap-detail").text_color, Some(t.muted()));
        }
    }

    #[test]
    fn overlay_capsule_confirm_keep_and_act_fire_their_own_callbacks() {
        let mut rt = mount(both()[0], capsule);
        assert_eq!(a11y(&rt, "cap-keep").map(|n| n["name"].clone()), Some("Keep recording".into()));
        assert_eq!(a11y(&rt, "cap-act").map(|n| n["name"].clone()), Some("Stop".into()));
        click(&mut rt, "cap-keep");
        click(&mut rt, "cap-act");
        assert_eq!(rt.state.log, ["keep", "act"]);
    }

    #[test]
    fn overlay_capsule_confirm_default_words_come_from_the_catalogue() {
        fn view(t: Theme<'static>) -> El {
            CapsuleConfirm::new("cap", "Remove it?").build(t)
        }
        let rt = mount(both()[0], view);
        assert_eq!(a11y(&rt, "cap-keep").map(|n| n["name"].clone()), Some("Keep".into()));
        assert_eq!(a11y(&rt, "cap-act").map(|n| n["name"].clone()), Some("Delete".into()));
    }
}
