//! What a list offers, and which of it a query keeps.
//!
//! [`Item`] is one entry the app offers: a file to mention or a command to run. [`filter`] ranks
//! them by a query, case-folded: the label's start first, then a word of the label that starts
//! with it, then the query anywhere in the label or the detail. Within a rank the app's order
//! stands, so a list the app has sorted (recent files first) stays so. An empty query keeps
//! everything in order.
//!
//! opencode ranks through its `opencode-search`, which sleipnir has not (D22); this is the small
//! pure ordering the lists need.

use rune::Icon;

/// One entry of a list: `Item::new("src/main.rs", "main.rs").detail("src").icon(&icons::CODE)`.
#[derive(Clone, Debug)]
pub struct Item {
    /// What the app knows it by, handed back when it is picked.
    pub id: String,
    /// What is drawn and what a pick writes: a file's name, a command's name (without the `/`).
    pub label: String,
    /// A muted line after the label: a file's folder, a command's description.
    pub detail: Option<String>,
    /// The keys that run it elsewhere, as chips at the row's end (`["Ctrl", "L"]`).
    pub keys: Vec<String>,
    /// A glyph before the label.
    pub icon: Option<&'static Icon>,
}

impl Item {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), detail: None, keys: Vec::new(), icon: None }
    }

    /// The muted line after the label. An empty one is none.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        self.detail = (!detail.is_empty()).then_some(detail);
        self
    }

    /// The keys that run it, one chip each.
    pub fn keys<S: Into<String>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// How well an item matches a folded query: lower is better, none is no match.
fn rank(item: &Item, query: &str) -> Option<u8> {
    let label = item.label.to_lowercase();
    if label.starts_with(query) {
        return Some(0);
    }
    if label.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(query)) {
        return Some(1);
    }
    let detail = item.detail.as_deref().map(str::to_lowercase);
    (label.contains(query) || detail.is_some_and(|d| d.contains(query))).then_some(2)
}

/// The items `query` keeps, best first (see the module docs).
pub fn filter<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    let query = query.to_lowercase();
    if query.is_empty() {
        return items.iter().collect();
    }
    let mut kept: Vec<(u8, &Item)> = items.iter().filter_map(|item| Some((rank(item, &query)?, item))).collect();
    kept.sort_by_key(|(rank, _)| *rank);
    kept.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests;
