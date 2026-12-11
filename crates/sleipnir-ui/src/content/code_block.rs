//! CodeBlock: highlighted code in a card, with Copy and Wrap (opencode's code card).
//!
//! ```ignore
//! CodeBlock::new("snippet", "fn main() {}\n")
//!     .language("rust")
//!     .wrap(s.wrap)
//!     .copied(s.copied)
//!     .line_numbers(true)
//!     .on_copy(|s: &mut App, tx| { s.copied = true; /* wake to clear it */ })
//!     .on_wrap(|s: &mut App, wrap| s.wrap = wrap)
//!     .build(t)
//! ```
//!
//! - **Card**: the kit's `layer_01` with [`RADIUS`]`.lg` corners and a hairline in the muted
//!   border, over a bar (the language in a faint [`TextRole::Meta`] label, then the toolbar) and
//!   the code in mono ([`TextRole::Code`]). Code is coloured by rune-kit's highlighter in the
//!   theme's code colours ([`syntax_theme`]): a language it has no lexer for gets its generic
//!   colouring, and no language or a plain one (`text`, `log`, `csv`) stays plain. The block
//!   fills the width it is given.
//! - **Wrap**: off (the default), long lines run on and the code scrolls sideways; on, they
//!   break at the block's width. The app holds the flag: `.wrap(bool)` draws it, `.on_wrap`
//!   hears the value a press asks for.
//! - **Copy**: a [`CopiedTick`]. A press puts the code on the clipboard, then calls `.on_copy`,
//!   where the app sets its `copied` flag and wakes itself to clear it after
//!   [`SHOW_SECS`](crate::feedback::copied::SHOW_SECS); while `.copied(true)` the button shows
//!   its check and reads "Copied".
//! - **Line numbers**: `.line_numbers(true)` puts a faint tabular number before each line; they
//!   are not selected or copied, and a wrapped line keeps its number on its first row. A final
//!   newline ends the last line and does not make another.
//! - **Accessibility**: the whole is a `group` named by its language, or `content.code.name`
//!   ("Code") without one;
//!   the code is a `code` element reading as the text; the Wrap button is a `button` named "Wrap
//!   lines" that reads as pressed while the block wraps; Copy reads "Copy" or "Copied".
//!
//! Keyed `<key>`; bar `<key>-bar`, language `<key>-lang`, `<key>-wrap`, `<key>-copy`; body
//! `<key>-body` (inside `<key>-scroll` unless wrapped); the code `<key>-code`, or with line
//! numbers each line `<key>-line-<i>` holding `<key>-no-<i>` and `<key>-text-<i>`.

use rune::{Align, Color, El, Span, Tx, TxHandler, col, el, icon, rich, row, text};
use rune_kit::syntax;

use super::prose::{code_ink, syntax_theme};
use crate::feedback::copied::{CopiedTick, GLYPH, SIZE};
use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion};
use crate::icons;

/// The code's inset from the card's sides and bottom.
const PAD: f32 = SPACE.md;
/// The bar's inset: its buttons ([`RADIUS`]`.sm`) sit [`SPACE`]`.xs` in from the card's `lg`
/// corner, which makes their corners concentric with it.
const BAR_PAD_X: f32 = SPACE.md;
const BAR_PAD_Y: f32 = SPACE.xs;
/// Between the toolbar's buttons.
const TOOLS_GAP: f32 = SPACE.xxs;
/// A line number to its line.
const NUMBER_GAP: f32 = SPACE.md;

type OnCopy = Box<dyn FnOnce(El, String) -> El>;
type OnWrap = Box<dyn FnOnce(El, bool) -> El>;

/// `CodeBlock::new("snippet", code).language("rust").wrap(wrap).copied(copied).build(t)`.
pub struct CodeBlock {
    key: String,
    code: String,
    language: Option<String>,
    wrap: bool,
    copied: bool,
    line_numbers: bool,
    on_copy: Option<OnCopy>,
    on_wrap: Option<OnWrap>,
}

impl CodeBlock {
    pub fn new(key: impl Into<String>, code: impl Into<String>) -> Self {
        Self { key: key.into(), code: code.into(), language: None, wrap: false, copied: false, line_numbers: false, on_copy: None, on_wrap: None }
    }

    /// The code's language as a fence names it (`rust`, `ts`, `sh`): it picks the colours, is
    /// shown in the bar and names the group.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Whether long lines break at the block's width (default: they scroll sideways).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Whether Copy shows its check now: the app sets it when the copy happens and clears it
    /// after about [`SHOW_SECS`](crate::feedback::copied::SHOW_SECS).
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// A number before each line (default off).
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.line_numbers = on;
        self
    }

    /// Copy was pressed: the code is on the clipboard already; set the `copied` flag here.
    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Box::new(move |button, code| {
            button.on_press(move |s: &mut S, tx: &mut Tx| {
                tx.copy(code.clone());
                f(s, tx);
            })
        }));
        self
    }

    /// Wrap was pressed, asking for the given value (the opposite of the current one).
    pub fn on_wrap<S: 'static>(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_wrap = Some(Box::new(move |button, next| button.on_press(move |s: &mut S| f(s, next))));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let name = self.language.clone().unwrap_or_else(|| sleipnir_i18n::t!("content.code.name").to_owned());
        let spans = highlight(t, self.language.as_deref(), &self.code);
        let shown = self.code.strip_suffix('\n').unwrap_or(&self.code);
        let code = if self.line_numbers { numbered(t, &self.key, shown, &spans, self.wrap) } else { plain(t, &self.key, shown, spans, self.wrap) };
        let inner = col().key(format!("{}-body", self.key)).role("code").px(PAD).pb(PAD).child(code);
        let body = if self.wrap { inner.w_full() } else { col().key(format!("{}-scroll", self.key)).w_full().scroll_x().child(inner) };
        let key = self.key.clone();
        let bar = self.bar(t);
        col()
            .key(key)
            .role("group")
            .label(name)
            .w_full()
            .min_w(0.0)
            .radius(RADIUS.lg)
            .fill(t.k.c.layer_01)
            .border(t.hair, t.border_muted())
            .border_layout()
            .clip_rounded(RADIUS.lg)
            .child(bar)
            .child(body)
    }

    /// The language to the left, the toolbar to the right.
    fn bar(self, t: Theme) -> El {
        let key = self.key;
        let lead = match &self.language {
            Some(language) => {
                t.typeset(TextRole::Meta, language.clone()).key(format!("{key}-lang")).color(t.faint()).truncate().grow(1.0).a11y_hidden()
            }
            None => el().key(format!("{key}-spacer")).grow(1.0).a11y_hidden(),
        };
        let mut wrap = wrap_button(t, &key, self.wrap);
        if let Some(attach) = self.on_wrap {
            wrap = attach(wrap, !self.wrap);
        }
        let mut copy = CopiedTick::new(format!("{key}-copy"), self.copied)
            .labels(sleipnir_i18n::t!("content.code.copy"), sleipnir_i18n::t!("content.code.copied"))
            .build(t);
        copy = match self.on_copy {
            Some(attach) => attach(copy, self.code),
            // Without a handler the press still copies: the app only needs to hear of it to show the tick.
            None => {
                let code = self.code;
                copy.on_press(TxHandler::any(move |tx: &mut Tx| tx.copy(code.clone())))
            }
        };
        row().key(format!("{key}-bar")).w_full().items_center().px(BAR_PAD_X).py(BAR_PAD_Y).gap(TOOLS_GAP).child(lead).child(wrap).child(copy)
    }
}

/// The Wrap toggle: a 24 pt ghost button, held in the pressed fill while the block wraps.
fn wrap_button(t: Theme, key: &str, on: bool) -> El {
    let c = &t.k.c;
    let label = sleipnir_i18n::t!("content.code.wrap");
    row()
        .key(format!("{key}-wrap"))
        .role("button")
        .label(label)
        .help(label)
        .checked(on)
        .focusable(true)
        .focus_default(t.p)
        .size(SIZE, SIZE)
        .radius(RADIUS.sm)
        .center()
        .fill(if on { c.pressed } else { Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .child(icon(&icons::TEXT_WRAP, GLYPH).color(if on { c.icon_base } else { c.icon_muted }).a11y_hidden())
}

/// The colour-only spans of `code` in `language`, in the theme's code colours; none for a
/// language the built-in highlighter leaves plain.
fn highlight(t: Theme, language: Option<&str>, code: &str) -> Vec<Span> {
    let language = language.map(str::to_ascii_lowercase);
    match language.as_deref() {
        Some(l) if syntax::known(l) => syntax_theme(t).spans(&syntax::Highlighter::builtin().highlight(Some(l), code), 0),
        _ => Vec::new(),
    }
}

/// Code as mono rich text in the code ink. Lines break anywhere when the card wraps; unwrapped
/// it sits in a sideways scroller with no width to break at.
fn line(t: Theme, shown: &str, spans: Vec<Span>) -> El {
    rich(shown.to_owned(), spans).font(t.font(TextRole::Code)).color(code_ink(t)).by_line().wrap_anywhere().wrap_greedy()
}

fn plain(t: Theme, key: &str, shown: &str, spans: Vec<Span>, wrap: bool) -> El {
    let code = line(t, shown, spans).key(format!("{key}-code"));
    if wrap { code.w_full() } else { code }
}

/// One row per line: its faint number (right-aligned in a column as wide as the last number),
/// then the line with the spans that fall on it.
fn numbered(t: Theme, key: &str, shown: &str, spans: &[Span], wrap: bool) -> El {
    let font = t.font(TextRole::Code);
    let count = shown.split('\n').count();
    let digits = count.to_string();
    let gutter = rune::text::measure(&digits, &[], t.tabular(font), None).0.ceil();
    let mut lines = col().w_full();
    let mut start = 0;
    for (i, content) in shown.split('\n').enumerate() {
        let end = start + content.len();
        let number = text((i + 1).to_string())
            .key(format!("{key}-no-{i}"))
            .font(t.tabular(font))
            .color(t.faint())
            .w(gutter)
            .align(Align::End)
            .unselectable()
            .a11y_hidden();
        let body = line(t, content, clip(spans, start, end)).key(format!("{key}-text-{i}"));
        let body = if wrap { body.grow(1.0).min_w(0.0) } else { body };
        lines = lines
            .child(row().key(format!("{key}-line-{i}")).w_full().items_start().gap(NUMBER_GAP).min_h(font.line_height).child(number).child(body));
        start = end + 1;
    }
    lines
}

/// The spans that fall within `from..to`, moved to start at 0.
fn clip(spans: &[Span], from: usize, to: usize) -> Vec<Span> {
    spans
        .iter()
        .filter(|s| (s.start as usize) < to && (s.end as usize) > from)
        .map(|s| Span { start: (s.start as usize).max(from) as u32 - from as u32, end: (s.end as usize).min(to) as u32 - from as u32, ..s.clone() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount, states};

    const RUST: &str = "fn main() {\n    println!(\"hello\");\n}\n";
    const LONG: &str = "let a_very_long_line = some_function_name(first_argument, second_argument, third_argument, fourth_argument);\n";

    fn rust(t: Theme<'static>) -> El {
        CodeBlock::new("cb", RUST)
            .language("rust")
            .on_copy(|s: &mut Mounted, _: &mut Tx| s.log.push("copy"))
            .on_wrap(|s: &mut Mounted, wrap| s.log.push(if wrap { "wrap" } else { "unwrap" }))
            .build(t)
            .w(320.0)
    }

    fn wrapped(t: Theme<'static>) -> El {
        CodeBlock::new("cb", RUST).language("rust").wrap(true).copied(true).build(t).w(320.0)
    }

    fn unnamed(t: Theme<'static>) -> El {
        CodeBlock::new("cb", "ls -la").build(t).w(320.0)
    }

    fn long(t: Theme<'static>) -> El {
        CodeBlock::new("cb", LONG).build(t).w(240.0)
    }

    fn long_wrapped(t: Theme<'static>) -> El {
        CodeBlock::new("cb", LONG).wrap(true).build(t).w(240.0)
    }

    fn numbers(t: Theme<'static>) -> El {
        CodeBlock::new("cb", RUST).language("rust").line_numbers(true).build(t).w(320.0)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    /// The plain path hands the highlighter's spans over unclipped: they must stop before the
    /// last newline, which the block does not show, even when a token is left open there.
    #[test]
    fn content_code_block_spans_stop_at_the_shown_text() {
        for src in ["let s = \"open\n", "/* open\n", "// note\n", "x = \"a\n\n", RUST] {
            let shown = src.strip_suffix('\n').unwrap_or(src).len();
            for t in both() {
                assert!(highlight(t, Some("rust"), src).iter().all(|s| s.end as usize <= shown), "{src:?}");
            }
        }
    }

    #[test]
    fn content_code_block_copy_puts_the_code_on_the_clipboard() {
        for (view, code) in [(rust as fn(Theme<'static>) -> El, RUST), (unnamed, "ls -la")] {
            let mut rt = mount(both()[0], view);
            let board = rune::clipboard::memory();
            rt.use_clipboard(&board);
            click(&mut rt, "cb-copy");
            rt.frame(0.0);
            assert_eq!(board.text().as_deref().map(String::as_str), Some(code), "with and without an on_copy");
        }
    }

    #[test]
    fn content_code_block_is_a_group_named_by_its_language_or_code() {
        for t in both() {
            let rt = mount(t, rust);
            let g = a11y(&rt, "cb").unwrap_or_default();
            assert_eq!((g["role"].as_str(), g["name"].as_str()), (Some("group"), Some("rust")), "{g}");
            assert_eq!(info(&rt, "cb-lang").text.as_deref(), Some("rust"));
            let rt = mount(t, unnamed);
            let g = a11y(&rt, "cb").unwrap_or_default();
            assert_eq!(g["name"].as_str(), Some("Code"), "{g}");
            assert!(!has(&rt, "cb-lang") && has(&rt, "cb-spacer"));
        }
    }

    #[test]
    fn content_code_block_reads_its_code_in_mono_on_layer_01() {
        for t in both() {
            let rt = mount(t, rust);
            let card = info(&rt, "cb");
            assert_eq!((card.fill, card.radius), (t.k.c.layer_01, RADIUS.lg));
            let code = info(&rt, "cb-code");
            assert_eq!(code.text.as_deref(), Some(RUST.trim_end()), "the final newline ends the last line");
            assert_eq!(code.text_style.map(|s| s.size), Some(t.font(TextRole::Code).size));
            assert_eq!(code.text_color, Some(code_ink(t)));
            assert_eq!(info(&rt, "cb-body").role, "code");
            assert!(a11y(&rt, "cb-lang").is_none(), "the group's name says it");
        }
    }

    #[test]
    fn content_code_block_the_bar_holds_the_language_then_wrap_and_copy() {
        let rt = mount(both()[0], rust);
        let (bar, lang) = (info(&rt, "cb-bar"), info(&rt, "cb-lang"));
        let (wrap, copy) = (info(&rt, "cb-wrap"), info(&rt, "cb-copy"));
        assert!(lang.rect[0] < wrap.rect[0] && wrap.rect[0] < copy.rect[0], "language, Wrap, Copy");
        assert!(copy.rect[0] + copy.rect[2] <= bar.rect[0] + bar.rect[2], "inside the bar");
        assert!(code_below(&rt, bar.rect), "the code is under the bar");
        assert_eq!((wrap.label.as_deref(), copy.label.as_deref()), (Some("Wrap lines"), Some("Copy")));
        assert_eq!((wrap.role, copy.role), ("button", "button"));
        assert!(wrap.focusable && copy.focusable);
    }

    fn code_below(rt: &rune::Runtime<Mounted>, bar: [f32; 4]) -> bool {
        info(rt, "cb-code").rect[1] >= bar[1] + bar[3]
    }

    #[test]
    fn content_code_block_copy_fires_its_callback() {
        let mut rt = mount(both()[0], rust);
        click(&mut rt, "cb-copy");
        assert_eq!(rt.state.log, ["copy"]);
    }

    #[test]
    fn content_code_block_copy_without_a_handler_still_presses() {
        let mut rt = mount(both()[0], unnamed);
        click(&mut rt, "cb-copy");
        assert!(rt.state.log.is_empty());
    }

    #[test]
    fn content_code_block_copied_shows_the_tick_and_reads_copied() {
        for t in both() {
            let (rest, done) = (mount(t, rust), mount(t, wrapped));
            assert_eq!(info(&rest, "cb-copy").label.as_deref(), Some("Copy"));
            assert_eq!(info(&done, "cb-copy").label.as_deref(), Some("Copied"));
            assert!(has(&rest, "copy-glyph") && !has(&rest, "tick"));
            assert!(has(&done, "tick") && !has(&done, "copy-glyph"));
        }
    }

    #[test]
    fn content_code_block_wrap_asks_for_the_opposite_and_reads_pressed() {
        let mut rt = mount(both()[0], rust);
        assert_eq!(states(&rt, "cb-wrap"), r#"["unchecked"]"#, "off at rest");
        click(&mut rt, "cb-wrap");
        assert_eq!(rt.state.log, ["wrap"], "unwrapped asks to wrap");
        let rt = mount(both()[0], wrapped);
        assert_eq!(states(&rt, "cb-wrap"), r#"["checked"]"#, "pressed while wrapped");
        assert_eq!(info(&rt, "cb-wrap").fill, both()[0].k.c.pressed, "held in the pressed fill");
        assert_eq!(info(&rt, "cb-wrap").label.as_deref(), Some("Wrap lines"));
    }

    #[test]
    fn content_code_block_wrapped_asks_to_unwrap() {
        fn on(t: Theme<'static>) -> El {
            CodeBlock::new("cb", RUST).wrap(true).on_wrap(|s: &mut Mounted, wrap| s.log.push(if wrap { "wrap" } else { "unwrap" })).build(t).w(320.0)
        }
        let mut rt = mount(both()[0], on);
        click(&mut rt, "cb-wrap");
        assert_eq!(rt.state.log, ["unwrap"]);
    }

    #[test]
    fn content_code_block_unwrapped_scrolls_sideways_wrapped_breaks_at_the_width() {
        let rt = mount(both()[0], long);
        assert!(has(&rt, "cb-scroll"));
        let (card, code) = (info(&rt, "cb"), info(&rt, "cb-code"));
        assert_eq!(card.rect[2], 240.0);
        assert!(code.rect[2] > card.rect[2], "the line runs past the card: {} in {}", code.rect[2], card.rect[2]);
        let rt = mount(both()[0], long_wrapped);
        assert!(!has(&rt, "cb-scroll"));
        let (card, code) = (info(&rt, "cb"), info(&rt, "cb-code"));
        assert!(code.rect[0] + code.rect[2] <= card.rect[0] + card.rect[2], "the code stays inside the card");
        assert!(code.rect[3] > t_line(), "it takes more than one row");
    }

    fn t_line() -> f32 {
        both()[0].font(TextRole::Code).line_height * 1.5
    }

    #[test]
    fn content_code_block_line_numbers_are_right_aligned_and_off_the_a11y_tree() {
        for t in both() {
            let rt = mount(t, numbers);
            for (i, n) in ["1", "2", "3"].into_iter().enumerate() {
                assert_eq!(info(&rt, &format!("cb-no-{i}")).text.as_deref(), Some(n));
                assert!(a11y(&rt, &format!("cb-no-{i}")).is_none());
            }
            assert!(!has(&rt, "cb-no-3"), "the final newline makes no fourth line");
            assert_eq!(info(&rt, "cb-text-1").text.as_deref(), Some("    println!(\"hello\");"));
            assert_eq!(info(&rt, "cb-no-0").text_color, Some(t.faint()));
            let (no, text) = (info(&rt, "cb-no-1"), info(&rt, "cb-text-1"));
            assert!(no.rect[0] + no.rect[2] < text.rect[0], "the number is left of its line");
            let (l0, l1) = (info(&rt, "cb-line-0").rect, info(&rt, "cb-line-1").rect);
            assert!(l1[1] > l0[1], "one row per line");
            assert!(!has(&rt, "cb-code"), "numbered code is its lines");
            assert!(inside(&rt, "cb-body", "cb-line-2").rect[3] > 0.0);
        }
    }

    #[test]
    fn content_code_block_spans_clip_to_the_line_they_fall_on() {
        let spans = [Span::new(0, 2), Span::new(3, 9), Span::new(12, 14)];
        let on = |a: usize, b: usize| clip(&spans, a, b).into_iter().map(|s| (s.start, s.end)).collect::<Vec<_>>();
        assert_eq!(on(0, 5), [(0, 2), (3, 5)], "a span cut at the line's end");
        assert_eq!(on(5, 11), [(0, 4)], "a span cut at the line's start");
        assert_eq!(on(10, 12), [], "no span, none kept");
        assert_eq!(on(12, 20), [(0, 2)]);
    }

    #[test]
    fn content_code_block_code_languages_are_coloured_plain_ones_not() {
        let t = both()[1];
        assert!(!highlight(t, Some("Rust"), "fn main() {}").is_empty(), "case does not matter");
        assert!(!highlight(t, Some("klingon"), "fn main() {}").is_empty(), "unknown code, generic colours");
        assert!(highlight(t, Some("text"), "fn main() {}").is_empty());
        assert!(highlight(t, None, "fn main() {}").is_empty());
    }
}
