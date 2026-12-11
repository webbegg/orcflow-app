//! Reply: the assistant's turn, prose across the column with no bubble.
//!
//! Ported from opencode-rune's session-view `timeline/parts.rs` (`markdown_view`), cut to the
//! Markdown itself: [`sleipnir_ui::content::Prose`] on our type and tokens, held to the reading
//! width. Opencode's streaming fade, find highlights, session chips, generated-UI blocks and
//! the reply's context menu are not here.
//!
//! ```ignore
//! Reply::new("reply-3", &answer).on_link(|s: &mut App, url| s.open(url)).build(t)
//! ```
//!
//! - **Look**: [`Prose`]'s: body text, code in cards, lists, quotes and tables, selectable. No
//!   fill and no padding: the words stand on the page, at the start of the line (the left in a
//!   left-to-right locale, the right in a right-to-left one: it follows the window's direction).
//! - **Streaming**: `.streaming(true)` for a reply still arriving (see [`Prose::streaming`]): an
//!   open `**bold`, code span or link draws as what it is about to become, never with its
//!   literal markers. Off (the default) the text is drawn as written.
//! - **Width**: at most [`READING_W`], less when the column is narrower; code and tables scroll
//!   sideways inside it.
//! - **Accessibility**: [`Prose`]'s own: headings, lists, quotes, code frames and tables are
//!   read as what they are, and the words are the reply's content.
//!
//! Parts, keyed `<key>` (the line) and `<key>-prose`; the Markdown keys its blocks `b<i>` inside.

use rune::{El, col};
use sleipnir_ui::content::Prose;
use sleipnir_ui::foundations::Theme;

use crate::READING_W;

type OnLink = Box<dyn FnOnce(Prose) -> Prose>;

/// `Reply::new("reply-3", markdown).build(t)`.
pub struct Reply {
    key: String,
    markdown: String,
    on_link: Option<OnLink>,
    streaming: bool,
}

impl Reply {
    /// A reply keyed `key` holding the Markdown `markdown`.
    pub fn new(key: impl Into<String>, markdown: impl Into<String>) -> Self {
        Self { key: key.into(), markdown: markdown.into(), on_link: None, streaming: false }
    }

    /// The reply is still arriving: its open tail draws as what it is about to become, never
    /// with its literal markers ([`Prose::streaming`]). Off by default.
    pub fn streaming(mut self, on: bool) -> Self {
        self.streaming = on;
        self
    }

    /// A link was pressed: `f` gets its url (links are plain styled text without one).
    pub fn on_link<S: 'static>(mut self, f: impl Fn(&mut S, &str) + 'static) -> Self {
        self.on_link = Some(Box::new(move |prose| prose.on_link(f)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut prose = Prose::new(format!("{}-prose", self.key), self.markdown).width(READING_W).streaming(self.streaming);
        if let Some(attach) = self.on_link {
            prose = attach(prose);
        }
        col().key(self.key).w_full().items_start().child(prose.build(t))
    }
}

#[cfg(test)]
mod tests {
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, info, mount};
    use sleipnir_ui::foundations::TextRole;

    use super::*;

    const ANSWER: &str = "Here is **the fix**, see [the docs](https://example.com).\n\n- one\n- two\n\n```rust\nfn main() {}\n```\n";

    fn reply(t: Theme<'static>) -> El {
        Reply::new("r", ANSWER).on_link(|s: &mut Mounted, _: &str| s.log.push("link")).build(t)
    }

    fn has(rt: &rune::Runtime<Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn chat_message_reply_is_prose_on_the_page_with_no_bubble() {
        for t in both() {
            let rt = mount(t, reply);
            assert!(has(&rt, "r") && has(&rt, "r-prose"));
            assert_eq!(info(&rt, "r").fill.a, 0.0, "no fill: the words stand on the page");
            let para = info(&rt, "b0");
            assert_eq!(para.text_style.map(|s| s.size), Some(t.font(TextRole::Body).size));
            assert_eq!(para.text_color, Some(t.text()));
            let roles: Vec<_> = rt.elements().into_iter().map(|e| e.role).collect();
            for role in ["list", "code"] {
                assert!(roles.contains(&role), "a {role} in {roles:?}");
            }
        }
    }

    #[test]
    fn chat_message_reply_starts_at_the_line_and_stays_inside_the_reading_width() {
        let rt = mount(both()[0], reply);
        let (line, prose) = (info(&rt, "r").rect, info(&rt, "r-prose").rect);
        assert_eq!(prose[0], line[0], "start-aligned");
        assert!(prose[2] <= READING_W.min(line[2]), "{prose:?} in {line:?}");
        assert!(a11y(&rt, "b0").is_some(), "its blocks are read as what they are");
    }

    /// The words the reply draws, with the kit's bidi marks left out.
    fn words(rt: &rune::Runtime<Mounted>) -> String {
        rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join("|").replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
    }

    #[test]
    fn chat_message_reply_streaming_passes_through_to_the_prose() {
        fn arriving(t: Theme<'static>) -> El {
            Reply::new("r", "Here is **the pla").streaming(true).build(t)
        }
        fn written(t: Theme<'static>) -> El {
            Reply::new("r", "Here is **the pla").build(t)
        }
        let t = both()[0];
        let open = words(&mount(t, arriving));
        assert!(open.contains("the pla") && !open.contains('*'), "no literal stars while it arrives: {open:?}");
        let plain = words(&mount(t, written));
        assert!(plain.contains("**the pla"), "as written when not streaming: {plain:?}");
    }

    #[test]
    fn chat_message_reply_without_a_link_handler_still_builds() {
        let t = both()[0];
        let rt = mount(t, |t| Reply::new("r", "plain").build(t));
        assert_eq!(info(&rt, "b0").text.as_deref(), Some("plain"));
    }
}
