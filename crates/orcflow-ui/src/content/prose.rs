//! Prose: Markdown on our type and tokens (rune-kit's `Markdown` in [`prose_style`]).
//!
//! ```ignore
//! Prose::new("notes", &doc.markdown)
//!     .width(560.0)
//!     .on_link(|s: &mut App, url| s.open(url))
//!     .build(t)
//! ```
//!
//! - **Type**: body text is [`TextRole::Body`]; headings step down the scale (levels 1 to 4 are
//!   [`TextRole::Headline`], `Display`, `Title` and `Strong`); inline code and code frames are
//!   [`TextRole::Code`] (inline code at the size the role gives it among body text).
//! - **Links** take the accent and underline only under the pointer. **Inline code** sits on a
//!   chip (the palette's inline-code fill). **Code frames** are the card of
//!   [`CodeBlock`](super::code_block::CodeBlock) (`layer_01`, [`RADIUS`]`.lg`, a muted hairline),
//!   coloured with the theme's code colours ([`syntax_theme`]). **Quotes** hang a
//!   [`QUOTE_RULE`]-wide rule off muted text. **Rules** (`---`) are invisible. **Tables** are the
//!   kit's card. **Task lists** draw checkboxes in the accent. Lists put their markers outside
//!   the text.
//! - **Width**: `.width(w)` is the text column's width (at most that wide), so wide code and
//!   tables scroll sideways inside it; without it the column is what the parent gives.
//! - **Streaming**: `.streaming(true)` is for text still arriving (a reply being written):
//!   rune-kit draws the open tail as what it is about to become (an emphasis, strong, strike or
//!   code span or a link still open is styled, never with its literal markers) and leaves out a
//!   run of markers at the very end and a trailing `|` line until it is a table. Off (the
//!   default) the text is drawn as written, so an unclosed `**` shows as two stars.
//! - **Accessibility**: the kit's: a heading is a `heading` of its level, a list a `list`, a
//!   quote a `blockquote`, a code frame a `code`, a table a `table`; a link is a link.
//!
//! Keyed `<key>`; the kit keys its top-level blocks `b<i>` and a list's items `i<i>` inside
//! them, so put one `Prose` in each container.

use rune::{Color, El, TextStyle};
use rune_kit::syntax::SyntaxTheme;
use rune_kit::{Markdown, MarkdownStyle};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// A quote's rule: a thin line.
pub const QUOTE_RULE: f32 = SPACE.xxs;
/// A code frame's padding.
const CODE_PAD: f32 = SPACE.md;
/// Inline code's chip: its padding past the text.
const CHIP_PAD: f32 = SPACE.xs;
/// A quote's text from its rule.
const QUOTE_PAD: f32 = SPACE.md;
/// A list's text from its marker column, and the gap between its items.
const LIST_INDENT: f32 = SPACE.xxl;
const LIST_GAP: f32 = SPACE.xs;
/// A nested list's indent: bullets, then numbers (a number is wider).
const NESTED_BULLETS: f32 = SPACE.lg;
const NESTED_NUMBERS: f32 = SPACE.xl + SPACE.xs;
/// A task's checkbox: its side, and where its left edge sits in the marker column.
const CHECKBOX: f32 = SPACE.lg;
const CHECKBOX_LEFT: f32 = SPACE.sm;

/// The kit's syntax colours for this theme's code colours (`Pal::syntax`): what code in prose
/// and in a [`CodeBlock`](super::code_block::CodeBlock) is coloured with.
pub fn syntax_theme(t: Theme) -> SyntaxTheme {
    t.p.syntax.syntax(SyntaxTheme::from_kit(t.k), t.p.diff_add, t.p.diff_del)
}

/// The ink of code no token colours.
pub fn code_ink(t: Theme) -> Color {
    t.p.syntax.parameter
}

/// The heading style of `level` (1 to 4): a step down the type scale each.
fn heading(t: Theme, level: u8) -> TextStyle {
    t.font(match level {
        1 => TextRole::Headline,
        2 => TextRole::Display,
        3 => TextRole::Title,
        _ => TextRole::Strong,
    })
}

/// Rune-kit's Markdown look on our tokens: [`MarkdownStyle::from_kit`] for what it has, with the
/// type, links, chips, frames, quotes, rules, tables and tasks above over it.
pub fn prose_style(t: Theme) -> MarkdownStyle {
    let (c, p) = (&t.k.c, t.p);
    let (body, code) = (t.font(TextRole::Body), t.font(TextRole::Code));
    let style = MarkdownStyle::from_kit(t.k)
        .text(t.text())
        .muted(t.muted())
        .link(t.accent())
        // Underlined only while hovered: the underline has no colour at rest.
        .link_underline(Color::TRANSPARENT)
        .link_hover(p.accent_hover)
        .inline_code_bg(p.inline_code_bg)
        .inline_code_font(code.size / body.size, code.weight)
        .inline_code_pad(CHIP_PAD)
        .code_block(c.layer_01, t.border_muted())
        .code_block_radius(RADIUS.lg)
        .code_block_padding(CODE_PAD, CODE_PAD)
        .code_block_font(code)
        .code_block_text(code_ink(t))
        .quote(t.border(), QUOTE_RULE, QUOTE_PAD, t.muted())
        .rule(Color::TRANSPARENT)
        .body_font(body)
        .heading_color(t.text())
        .list(LIST_INDENT, LIST_GAP)
        .list_markers_outside(true)
        .list_nested_indent(NESTED_BULLETS, NESTED_NUMBERS)
        .task_checkbox(CHECKBOX, RADIUS.sm, CHECKBOX_LEFT, None, p.accent, p.on_fill, Color::TRANSPARENT, t.border())
        .table_card(t.k)
        .syntax_theme(syntax_theme(t));
    (1..=4).fold(style, |s, level| s.heading_font(level, heading(t, level)))
}

type Link = Box<dyn FnOnce(Markdown) -> Markdown>;

/// `Prose::new("notes", src).width(560.0).build(t)`.
pub struct Prose {
    key: String,
    src: String,
    width: Option<f32>,
    on_link: Option<Link>,
    streaming: bool,
}

impl Prose {
    /// The Markdown `src`, keyed `key`.
    pub fn new(key: impl Into<String>, src: impl Into<String>) -> Self {
        Self { key: key.into(), src: src.into(), width: None, on_link: None, streaming: false }
    }

    /// The text column's width in points: wide code and tables scroll sideways within it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// A link was pressed: `f` gets its url (links are plain styled text without one).
    pub fn on_link<S: 'static>(mut self, f: impl Fn(&mut S, &str) + 'static) -> Self {
        self.on_link = Some(Box::new(move |md| md.on_link(f)));
        self
    }

    /// The Markdown is still arriving (a reply being written): the open tail draws as what it is
    /// about to become, never with its literal markers (see the module docs). Off by default: the
    /// text is drawn as written.
    pub fn streaming(mut self, on: bool) -> Self {
        self.streaming = on;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut style = prose_style(t);
        let width = self.width.filter(|w| w.is_finite() && *w > 0.0);
        if let Some(width) = width {
            style = style.text_width(width);
        }
        let mut md = Markdown::new(self.src).scroll_wide(true).selectable(true).streaming(self.streaming);
        if let Some(attach) = self.on_link {
            md = attach(md);
        }
        let prose = md.render(&style).key(self.key);
        match width {
            Some(width) => prose.max_w(width),
            None => prose,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, mount};

    const DOC: &str = "# Title\n\nSome *text* with `code` and a [link](https://example.com).\n\n## Sub\n\n- one\n- two\n\n- [x] done\n- [ ] todo\n\n> quoted\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n";

    fn doc(t: Theme<'static>) -> El {
        Prose::new("doc", DOC).width(360.0).on_link(|s: &mut Mounted, _: &str| s.log.push("link")).build(t)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn content_prose_is_keyed_and_its_headings_are_headings_on_the_type_scale() {
        for t in both() {
            let rt = mount(t, doc);
            assert!(has(&rt, "doc"));
            for (key, level, role) in [("b0", 1, TextRole::Headline), ("b2", 2, TextRole::Display)] {
                let h = a11y(&rt, key).unwrap_or_default();
                assert_eq!(h["role"].as_str(), Some("heading"), "{h}");
                assert_eq!(h["level"].as_u64(), Some(level), "{h}");
                assert_eq!(info(&rt, key).text_style.map(|s| s.size), Some(t.font(role).size));
            }
            assert_eq!(info(&rt, "b0").text.as_deref(), Some("Title"));
            assert_eq!(info(&rt, "b0").text_color, Some(t.text()));
        }
    }

    #[test]
    fn content_prose_body_is_the_body_role_and_code_a_card_on_layer_01() {
        for t in both() {
            let rt = mount(t, doc);
            let para = info(&rt, "b1");
            assert_eq!(para.text_style.map(|s| s.size), Some(t.font(TextRole::Body).size));
            assert_eq!(para.text_color, Some(t.text()));
            let code = rt.elements().into_iter().filter(|e| e.role == "code").collect::<Vec<_>>();
            assert_eq!(code.len(), 1, "one code frame: {:?}", code.iter().map(|e| &e.key).collect::<Vec<_>>());
            assert_eq!((code[0].fill, code[0].radius), (t.k.c.layer_01, RADIUS.lg));
        }
    }

    #[test]
    fn content_prose_a_quote_a_table_and_lists_render() {
        let rt = mount(both()[0], doc);
        let roles: Vec<_> = rt.elements().into_iter().map(|e| e.role).collect();
        for role in ["list", "blockquote", "table"] {
            assert!(roles.contains(&role), "no {role} in {roles:?}");
        }
    }

    #[test]
    fn content_prose_width_is_the_text_column_and_a_bad_one_is_ignored() {
        fn bad(t: Theme<'static>) -> El {
            Prose::new("doc", DOC).width(f32::NAN).build(t)
        }
        let rt = mount(both()[0], doc);
        assert!(info(&rt, "doc").rect[2] <= 360.0 + 0.5, "{:?}", info(&rt, "doc").rect);
        let rt = mount(both()[0], bad);
        assert!(has(&rt, "doc"));
    }

    /// Every drawn text of the mounted prose, joined.
    fn drawn(rt: &rune::Runtime<Mounted>) -> String {
        // The kit isolates word runs with bidi marks: leave them out.
        rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join("|").replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
    }

    #[test]
    fn content_prose_streaming_draws_an_open_emphasis_without_its_stars_and_not_streaming_as_written() {
        fn streaming(t: Theme<'static>) -> El {
            Prose::new("doc", "Here is **the pla").streaming(true).build(t)
        }
        fn whole(t: Theme<'static>) -> El {
            Prose::new("doc", "Here is **the pla").build(t)
        }
        for t in both() {
            let open = drawn(&mount(t, streaming));
            assert!(open.contains("the pla") && !open.contains('*'), "no literal stars while it arrives: {open:?}");
            let written = drawn(&mount(t, whole));
            assert!(written.contains("**the pla"), "as written when not streaming: {written:?}");
        }
    }

    #[test]
    fn content_prose_style_follows_the_theme() {
        for t in both() {
            let _ = prose_style(t);
        }
        let [light, dark] = both();
        assert_ne!(syntax_theme(light), syntax_theme(dark), "code takes the theme's colours");
        assert_eq!(code_ink(dark), dark.p.syntax.parameter);
    }
}
