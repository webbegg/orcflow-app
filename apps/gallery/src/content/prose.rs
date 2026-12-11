//! Prose & code.
//!
//! Prose draws one representative Markdown document on our type: headings, a paragraph with a
//! link and inline code, a list, a task list, a quote, a table and a fenced code block. CodeBlock
//! shows the same Rust three ways: scrolling sideways, wrapped, and just copied (its Copy button
//! showing the tick, with line numbers). Nothing here presses: the handlers do nothing, as on
//! the other pages.

use rune::{Cx, El, Tx, col};
use sleipnir_shell::App;
use sleipnir_ui::content::code_block::CodeBlock;
use sleipnir_ui::content::prose::Prose;
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// The document's text column, and a code block's width.
const PROSE_W: f32 = 520.0;
const CODE_W: f32 = 420.0;

const DOC: &str = "\
# Reading in Sleipnir

Prose sets **Markdown** on the library's type. A [link](https://example.com) underlines only
under the pointer, and `inline code` sits on a quiet chip.

## What it covers

- Headings that step down the type scale
- Lists, with their markers outside the text
  - and nested ones

### Next steps

- [x] Pick a theme
- [x] Write the first note
- [ ] Share it

> A quote hangs off a thin rule, in muted text.

| Piece | Draws |
| --- | --- |
| Prose | Markdown |
| CodeBlock | Code in a card |

```rust
fn greet(name: &str) -> String {
    format!(\"Hello, {name}!\")
}
```
";

const SNIPPET: &str = "\
use std::collections::HashMap;

fn count_words(text: &str) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word).or_insert(0) += 1; // one more of this word, wherever it appears in the text
    }
    counts
}
";

/// A press the gallery ignores: the specimens show how a piece looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

fn block(key: &str) -> CodeBlock {
    CodeBlock::new(key, SNIPPET).language("rust").on_copy(nop).on_wrap(|_: &mut App, _: bool| {})
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let prose = section(t, "prose-doc", "Prose", Prose::new("doc", DOC).width(PROSE_W).on_link(|_: &mut App, _: &str| {}).build(t));
    let code = section(
        t,
        "code-blocks",
        "Code blocks",
        tiles(
            "code-tiles",
            vec![
                col().key("code-scrolling").w(CODE_W).child(block("code-rust").build(t)),
                col().key("code-wrapping").w(CODE_W).child(block("code-wrapped").wrap(true).build(t)),
                col().key("code-copying").w(CODE_W).child(block("code-copied").line_numbers(true).copied(true).build(t)),
            ],
        ),
    );
    page(t, "prose", "Prose & code", "Markdown on our type, and code in a card you can copy.", vec![prose, code])
}
