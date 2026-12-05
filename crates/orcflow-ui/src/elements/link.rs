//! Link: an inline text link in the accent ink, underlined only under the pointer (opencode's
//! markdown style: `markdown.css` links, `style::markdown_style`).
//!
//! A link reads as `link` and is a Tab stop. Give it `.href(url)` (rune's `El::href`: the press
//! opens the address, on the web it is a real `<a>`) or an `.on_press(..)` callback over the
//! app's state. `.muted()` is the quiet footer link (muted ink, text ink on hover) and
//! `.external()` ends it with a ↗.
//!
//! The underline is a rule of its own that the hover group reveals, so it spans the text and
//! shows with the keyboard ring too; a link is one line (it does not wrap).

use rune::{Cursor, El, Tx, col, el, icon, row, text};
use rune_kit::Acts;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// The underline's weight: a CSS `text-decoration` of 1 point, not a device hairline.
const UNDERLINE_H: f32 = 1.0;
/// How far the underline sits above the bottom of the text's line, under the baseline.
const UNDERLINE_RISE: f32 = 2.0;
/// The ↗ of an external link, and its gap from the words (`link_icons(14, 4)`).
const EXTERNAL_ICON: f32 = 14.0;
const EXTERNAL_GAP: f32 = SPACE.xs;

/// `Link::new("Read the docs").href("https://example.com").build(t)`.
pub struct Link {
    label: String,
    href: Option<String>,
    muted: bool,
    external: bool,
    role: TextRole,
    acts: Acts,
}

impl Link {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), href: None, muted: false, external: false, role: TextRole::Row, acts: Acts::new() }
    }

    /// Where it goes: pressing opens the address (`El::href`). An `on_press` set as well runs
    /// instead.
    pub fn href(mut self, url: impl Into<String>) -> Self {
        self.href = Some(url.into());
        self
    }

    /// What pressing it does, over the app's state `S`.
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.acts.press_tx(f);
        self
    }

    /// Muted ink at rest and the text ink on hover: a footer's quiet link.
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    /// A trailing ↗: the link leaves the app.
    pub fn external(mut self) -> Self {
        self.external = true;
        self
    }

    /// The type of the words, to match the text around the link (a row's 13 pt unless set).
    pub fn text(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let (rest, hover) = if self.muted { (t.muted(), t.text()) } else { (t.accent(), t.p.accent_hover) };
        let font = t.font(self.role);
        // The words, with their underline pinned along the foot of the line.
        let underline = el()
            .key("underline")
            .pin(Some(0.0), None, Some(0.0), Some(UNDERLINE_RISE))
            .h(UNDERLINE_H)
            .fill(hover)
            .group_opacity(0.0, 1.0)
            .a11y_hidden();
        let words =
            col().key("words").child(text(self.label.clone()).key("label").font(font).color(rest).group_color(hover).a11y_hidden()).child(underline);
        let mut e = row()
            .role("link")
            .label(self.label)
            .gap(EXTERNAL_GAP)
            .center_y()
            .radius(RADIUS.xs)
            .cursor(Cursor::Pointer)
            .hover_group()
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .focusable(true)
            .focus_default(t.p)
            .child(words);
        if self.external {
            e = e.child(icon(&icons::ARROW_UP_RIGHT, EXTERNAL_ICON).key("arrow").color(rest).group_color(hover).a11y_hidden());
        }
        if let Some(url) = self.href {
            e = e.href(url);
        }
        self.acts.apply(e, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn view(t: Theme<'static>) -> El {
        row()
            .gap(SPACE.lg)
            .child(Link::new("Docs").href("https://example.com/docs").build(t).key("accent"))
            .child(Link::new("Privacy").href("/privacy").muted().build(t).key("muted"))
            .child(Link::new("Release notes").href("https://example.com/notes").external().build(t).key("external"))
            .child(Link::new("Undo").on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("undo")).build(t).key("callback"))
            .child(Link::new("Both").href("https://example.com").on_press(|s: &mut Mounted, _: &mut Tx| s.log.push("both")).build(t).key("both"))
    }

    #[test]
    fn elements_link_tells_its_address_and_a_handler_runs_instead_of_it() {
        let t = both()[0];
        assert_eq!(Link::new("Docs").href("https://example.com/docs").build(t).link_url(), Some("https://example.com/docs"));
        assert_eq!(Link::new("Undo").on_press(|_: &mut Mounted, _: &mut Tx| {}).build(t).link_url(), None);
        let mut rt = mount(t, view);
        assert_eq!(a11y(&rt, "callback").and_then(|n| n.get("role").cloned()), Some("link".into()), "a link without an address is still a link");
        click(&mut rt, "callback");
        click(&mut rt, "both");
        assert_eq!(rt.state.log, ["undo", "both"]);
    }

    #[test]
    fn elements_link_reads_as_a_link_in_the_accent_ink() {
        for t in both() {
            let rt = mount(t, view);
            for key in ["accent", "muted", "external", "callback"] {
                let l = info(&rt, key);
                assert_eq!(l.role, "link", "{key}");
                assert!(l.focusable, "{key}");
            }
            assert_eq!(info(&rt, "accent").label.as_deref(), Some("Docs"));
            assert_eq!(inside(&rt, "accent", "label").text_color, Some(t.accent()));
            assert_eq!(inside(&rt, "muted", "label").text_color, Some(t.muted()));
            assert_eq!(inside(&rt, "callback", "label").text_color, Some(t.accent()));
        }
    }

    #[test]
    fn elements_link_underlines_only_under_the_pointer() {
        for t in both() {
            let mut rt = mount(t, view);
            assert_eq!(inside(&rt, "accent", "underline").opacity, 0.0);
            let r = info(&rt, "accent").rect;
            rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            assert_eq!(inside(&rt, "accent", "underline").opacity, 1.0);
            assert_eq!(inside(&rt, "muted", "underline").opacity, 0.0, "only the hovered link");
            assert_eq!(inside(&rt, "accent", "underline").fill, t.p.accent_hover);
        }
    }

    #[test]
    fn elements_link_muted_turns_to_the_text_ink_on_hover() {
        for t in both() {
            let mut rt = mount(t, view);
            let r = info(&rt, "muted").rect;
            rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            // The hover blends in linear light, so the ink lands within rounding of the token.
            let near = |a: Option<rune::Color>, b: rune::Color| {
                a.is_some_and(|a| (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() + (a.a - b.a).abs() < 1e-3)
            };
            assert!(near(inside(&rt, "muted", "label").text_color, t.text()));
            assert!(near(Some(inside(&rt, "muted", "underline").fill), t.text()));
        }
    }

    #[test]
    fn elements_link_external_ends_with_an_arrow() {
        for t in both() {
            let rt = mount(t, view);
            let (l, arrow) = (info(&rt, "external"), inside(&rt, "external", "arrow"));
            assert!(arrow.rect[0] > inside(&rt, "external", "label").rect[0]);
            assert!(arrow.rect[0] + arrow.rect[2] <= l.rect[0] + l.rect[2] + 1e-3);
            let plain = info(&rt, "accent");
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("arrow") && e.path.starts_with(&plain.path)));
        }
    }
}
