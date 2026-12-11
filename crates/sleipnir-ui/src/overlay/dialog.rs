//! DialogPanel: the card of a dialog, a title over a body over a footer.
//!
//! `DialogPanel::new("rename", "Rename capture").description("Names show in the list.")
//! .child(field).footer(vec![cancel, save]).on_close(..).build(t)` is a column on the overlay
//! elevation: `RADIUS.xl` corners, a hairline, the page's base fill, and
//! [`METRICS`]`.detail_pad` on every side with `SPACE.lg` between its blocks.
//!
//! - **Title** ([`TextRole::Title`]), wrapping, then an optional **description** in muted
//!   [`TextRole::Description`]. The card reads as a `dialog` (or an `alertdialog` with
//!   `.alert(true)`) named by the title and described by the description; the texts themselves
//!   stay out of the accessibility tree.
//! - **Body**: what `.child(..)` adds, `SPACE.md` apart. It shrinks when the card is capped (a
//!   body that may be taller than the window scrolls: give it a scroll view). On a card of a
//!   fixed height (a modal at `Fit::Fixed`, or one given an `.h(..)`) `.stretch(true)` makes it
//!   take the room left, so the footer sits at the foot; without, the card is as tall as its
//!   content (a grown body has no height of its own in a card that has none).
//! - **Footer**: what `.footer(..)` gives, right-aligned, `SPACE.sm` apart. One primary button
//!   in it at most.
//! - **Close**: a cross in the top corner, named "Close", only when `.on_close(..)` is set. It
//!   comes last in the tab order, so a modal opens on its body or footer, not on the cross.
//!
//! The panel has no width of its own: [`Modal`](crate::overlay::modal::Modal) sizes it at a
//! [`DialogSize`](crate::dialog::DialogSize), and in place (a gallery, a settings page) the
//! caller gives it a `.w(..)`. Parts are keyed `<key>-title`, `-description`, `-body`, `-footer`
//! and `-close`.

use rune::{El, Tx, col, icon, row};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{Elevation, METRICS, RADIUS, SPACE, TextRole, Theme, motion};
use crate::widgets::DIALOG_CLOSE;

/// The room around the blocks, on every side.
const PAD: f32 = METRICS.detail_pad;
/// Between the title block, the body and the footer.
const GAP: f32 = SPACE.lg;
/// A title to its description.
const TITLE_GAP: f32 = SPACE.xs;
/// Between the blocks of the body, and between the footer's buttons.
const BODY_GAP: f32 = SPACE.md;
const FOOTER_GAP: f32 = SPACE.sm;
/// The close cross's box, and the room the title leaves for it.
const CLOSE: f32 = SPACE.xl;
const CLOSE_ROOM: f32 = CLOSE + SPACE.sm;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `DialogPanel::new("rename", "Rename capture").description("..").child(body).footer(buttons)
/// .on_close(|s: &mut App, _| ..).build(t)`.
pub struct DialogPanel {
    key: String,
    title: String,
    description: Option<String>,
    body: Vec<El>,
    footer: Vec<El>,
    close: Option<Acts>,
    alert: bool,
    stretch: bool,
}

impl DialogPanel {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            body: Vec::new(),
            footer: Vec::new(),
            close: None,
            alert: false,
            stretch: false,
        }
    }

    /// A muted line (or several) under the title: what this is for. The dialog's description.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }

    /// A block of the body.
    pub fn child(mut self, el: El) -> Self {
        self.body.push(el);
        self
    }

    /// The buttons at the foot, right-aligned.
    pub fn footer(mut self, buttons: Vec<El>) -> Self {
        self.footer = buttons;
        self
    }

    /// The cross in the corner asks to close: the app closes it. Without it there is no cross.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.close = Some(acts);
        self
    }

    /// Read as an `alertdialog` (something that needs an answer, such as a destructive
    /// confirmation) instead of a `dialog`.
    pub fn alert(mut self, on: bool) -> Self {
        self.alert = on;
        self
    }

    /// The body takes the height the card has left, for a card of a fixed height: the footer
    /// then sits at the foot. Leave it off (the default) for a card as tall as its content.
    pub fn stretch(mut self, on: bool) -> Self {
        self.stretch = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;
        let closable = self.close.is_some();

        let mut head = col()
            .key(part(&key, "head"))
            .w_full()
            .gap(TITLE_GAP)
            .child(t.typeset(TextRole::Title, self.title.clone()).key(part(&key, "title")).wrap().w_full().a11y_hidden());
        if let Some(d) = &self.description {
            head = head.child(t.typeset(TextRole::Description, d.clone()).key(part(&key, "description")).wrap().w_full().a11y_hidden());
        }
        if closable {
            head = head.pr(CLOSE_ROOM);
        }

        let mut card = col()
            .key(key.clone())
            .role(if self.alert { "alertdialog" } else { "dialog" })
            .label(self.title)
            .padding(PAD)
            .gap(GAP)
            .radius(RADIUS.xl)
            .fill(c.bg_base)
            .border(t.hair, t.border())
            .child(head);
        if let Some(d) = self.description {
            card = card.description(d);
        }
        if !self.body.is_empty() || self.stretch {
            let body = col().key(part(&key, "body")).w_full().shrink().min_h(0.0).gap(BODY_GAP).children(self.body);
            card = card.child(if self.stretch { body.grow(1.0) } else { body });
        }
        if !self.footer.is_empty() {
            card = card.child(row().key(part(&key, "footer")).w_full().justify_end().center_y().gap(FOOTER_GAP).children(self.footer));
        }
        if let Some(acts) = self.close {
            // Centred on the title's first line, and as far from the side as from the top.
            let inset = PAD + (t.font(TextRole::Title).line_height - CLOSE) / 2.0;
            let cross = row()
                .key(part(&key, "close"))
                .role("button")
                .label(sleipnir_i18n::t!("overlay.close"))
                .focusable(true)
                .focus_default(t.p)
                .size(CLOSE, CLOSE)
                .radius(RADIUS.sm)
                .center()
                .hover(c.hover)
                .press(c.pressed)
                .hover_motion(motion::INSTANT, motion::INSTANT)
                .child(icon(&DIALOG_CLOSE, t.metrics().icon).key("glyph").color(c.icon_muted).a11y_hidden());
            let (left, right) = if sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl { (Some(inset), None) } else { (None, Some(inset)) };
            card = card.child(acts.apply(cross, true).pin(left, Some(inset), right, None));
        }
        t.elevate(card, Elevation::Overlay)
    }
}

#[cfg(test)]
mod tests {
    use rune::Runtime;

    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    const W: f32 = 360.0;

    fn rename(t: Theme<'static>) -> El {
        DialogPanel::new("d", "Rename capture")
            .description("Names show in the list.")
            .child(rune::el().key("field").h(32.0).w_full())
            .footer(vec![rune::el().key("cancel").size(60.0, 28.0).focusable(true), rune::el().key("save").size(60.0, 28.0).focusable(true)])
            .on_close(|s: &mut Mounted, _: &mut Tx| s.log.push("close"))
            .build(t)
            .w(W)
    }

    fn plain(t: Theme<'static>) -> El {
        DialogPanel::new("p", "Heads up").child(rune::el().key("field").h(32.0).w_full()).build(t).w(W)
    }

    fn mounted(view: fn(Theme<'static>) -> El, which: usize) -> Runtime<Mounted> {
        mount(both()[which], view)
    }

    #[test]
    fn overlay_dialog_is_a_dialog_named_by_its_title_and_described() {
        for i in 0..2 {
            let rt = mounted(rename, i);
            let node = a11y(&rt, "d").unwrap_or_default();
            assert_eq!(node["role"], "dialog");
            assert_eq!(node["name"], "Rename capture");
            assert_eq!(node["description"], "Names show in the list.");
            let tree = node.to_string();
            assert_eq!(tree.matches("Rename capture").count(), 1, "the title is the name once: {tree}");
            assert_eq!(tree.matches("Names show in the list.").count(), 1, "the description once: {tree}");
            for part in ["title", "description"] {
                assert!(a11y(&rt, &format!("d-{part}")).is_none(), "{part} is out of the tree");
            }
        }
    }

    #[test]
    fn overlay_dialog_alert_reads_as_an_alertdialog() {
        fn view(t: Theme<'static>) -> El {
            DialogPanel::new("a", "Delete?").alert(true).build(t).w(W)
        }
        let rt = mounted(view, 0);
        assert_eq!(a11y(&rt, "a").map(|n| n["role"].clone()), Some("alert-dialog".into()));
    }

    #[test]
    fn overlay_dialog_draws_the_tokens_surface() {
        for t in both() {
            let rt = mount(t, rename);
            let card = info(&rt, "d");
            assert_eq!((card.radius, card.fill, card.border_color), (RADIUS.xl, t.k.c.bg_base, Some(t.border())));
            assert_eq!(card.rect[2], W);
            let title = inside(&rt, "d", "d-title");
            assert_eq!(title.text_color, Some(t.text()));
            assert_eq!(inside(&rt, "d", "d-description").text_color, Some(t.muted()));
            assert_eq!(title.rect[0] - card.rect[0], PAD, "the title starts one padding in");
            assert!(title.rect[1] > card.rect[1] && card.rect[3] > 0.0);
        }
    }

    #[test]
    fn overlay_dialog_footer_is_right_aligned_below_the_body() {
        let rt = mounted(rename, 0);
        let (card, body, footer) = (info(&rt, "d"), info(&rt, "d-body"), info(&rt, "d-footer"));
        let (cancel, save) = (info(&rt, "cancel"), info(&rt, "save"));
        assert!(body.rect[1] + body.rect[3] <= footer.rect[1], "the footer is under the body");
        assert_eq!(save.rect[0] + save.rect[2], card.rect[0] + card.rect[2] - PAD, "the last button ends on the right padding");
        assert_eq!(cancel.rect[0] + cancel.rect[2] + FOOTER_GAP, save.rect[0], "buttons FOOTER_GAP apart");
    }

    #[test]
    fn overlay_dialog_card_wraps_its_body_and_pads_the_foot() {
        for (view, key, last) in [(plain as fn(_) -> _, "p", "p-body"), (rename, "d", "d-footer")] {
            let rt = mounted(view, 0);
            let (card, body, end) = (info(&rt, key), info(&rt, &format!("{key}-body")), info(&rt, last));
            assert_eq!(body.rect[3], 32.0, "{key}: the body keeps its child's height");
            assert_eq!(card.rect[1] + card.rect[3], end.rect[1] + end.rect[3] + PAD, "{key}: one padding under the last block");
        }
    }

    /// The gallery's row: a wrapping, centring flex row inside a full-width one.
    #[test]
    fn overlay_dialog_card_in_a_wrapping_row_keeps_its_body() {
        fn view(t: Theme<'static>) -> El {
            rune::row().w_full().child(rune::row().flex_wrap().center_y().grow(1.0).child(plain(t)))
        }
        let rt = mounted(view, 0);
        let (card, body) = (info(&rt, "p"), info(&rt, "p-body"));
        assert_eq!(body.rect[3], 32.0);
        assert_eq!(card.rect[1] + card.rect[3], body.rect[1] + body.rect[3] + PAD);
    }

    #[test]
    fn overlay_dialog_stretch_pushes_the_footer_to_the_foot_of_a_fixed_card() {
        fn view(t: Theme<'static>) -> El {
            DialogPanel::new("s", "Fixed")
                .stretch(true)
                .child(rune::el().key("field").h(32.0).w_full())
                .footer(vec![rune::el().key("ok").size(60.0, 28.0)])
                .build(t)
                .size(W, 280.0)
        }
        let rt = mounted(view, 0);
        let (card, footer) = (info(&rt, "s"), info(&rt, "s-footer"));
        assert_eq!(card.rect[3], 280.0);
        assert_eq!(footer.rect[1] + footer.rect[3], card.rect[1] + card.rect[3] - PAD, "the footer is on the bottom padding");
        assert_eq!(info(&rt, "field").rect[3], 32.0, "the body keeps its child");
    }

    #[test]
    fn overlay_dialog_close_cross_is_named_and_only_with_on_close() {
        let mut rt = mounted(rename, 0);
        let close = a11y(&rt, "d-close").unwrap_or_default();
        assert_eq!((close["role"].clone(), close["name"].clone()), ("button".into(), "Close".into()));
        let (card, cross) = (info(&rt, "d"), info(&rt, "d-close"));
        assert!(cross.focusable && cross.rect[0] + cross.rect[2] <= card.rect[0] + card.rect[2], "inside the card, top corner");
        assert_eq!(cross.rect[2], CLOSE);
        click(&mut rt, "d-close");
        assert_eq!(rt.state.log, ["close"]);
        let rt = mounted(plain, 0);
        assert!(a11y(&rt, "p-close").is_none(), "no on_close, no cross");
    }

    #[test]
    fn overlay_dialog_title_leaves_room_for_the_cross() {
        let rt = mounted(rename, 0);
        let (title, cross) = (info(&rt, "d-title"), info(&rt, "d-close"));
        assert!(title.rect[0] + title.rect[2] <= cross.rect[0], "the title ends before the cross");
    }

    #[test]
    fn overlay_dialog_cross_is_last_in_the_tab_order() {
        let mut rt = mounted(rename, 0);
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
        rt.frame(0.0);
        let first = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(first.as_deref(), Some("cancel"), "Tab starts in the footer, not on the cross");
    }
}
