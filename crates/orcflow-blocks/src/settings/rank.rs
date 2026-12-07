//! `rank`: which of an app's settings entries a query finds, best first. Pure.
//!
//! ```ignore
//! let entries = [
//!     SettingsEntry::page("appearance", "Appearance"),
//!     SettingsEntry::setting("theme", "Theme", "Appearance").keywords(["dark", "light"]),
//! ];
//! let hits = rank(&entries, " the ");
//! ```
//!
//! - **Order**: an entry is placed by its best match, in four tiers: its title starts with the
//!   query, a *word* of its title does (`Mode` in "Dark mode"), the query is anywhere in its
//!   title, a keyword contains it. Within a tier the entries keep the order they were given.
//! - **Folding**: the query is trimmed and both sides are case-folded (`to_lowercase`), so
//!   `" DARK "` finds "Dark mode". A word is a run of letters and digits.
//! - **Nothing**: an empty (or blank) query matches nothing; it is not "everything".
//! - **Entries**: an [`SettingsEntry`] is what the page lists in its search: a [`Kind::Page`]
//!   (a place in the rail) or a [`Kind::Setting`] (a row on a page, with a `location` saying
//!   where: "Appearance"). `id` is the app's own; the page asks it to open an entry by it.

/// What an entry is: a page of the app's settings, or one setting on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Page,
    Setting,
}

/// One thing the settings search can find.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsEntry {
    /// The app's id for it: unique among the entries (the page keeps the first of a repeat).
    pub id: String,
    /// What the result reads.
    pub title: String,
    /// Where it is ("Appearance"), muted beside the title; empty for none.
    pub location: String,
    /// Other words that find it, though its title doesn't say them.
    pub keywords: Vec<String>,
    pub kind: Kind,
}

impl SettingsEntry {
    /// A page of the settings, `id` and `title`.
    pub fn page(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), location: String::new(), keywords: Vec::new(), kind: Kind::Page }
    }

    /// A setting `id` named `title`, found on the page named `location`.
    pub fn setting(id: impl Into<String>, title: impl Into<String>, location: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), location: location.into(), keywords: Vec::new(), kind: Kind::Setting }
    }

    /// Words that find it besides its title.
    pub fn keywords<K: Into<String>>(mut self, words: impl IntoIterator<Item = K>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }
}

/// How well an entry matches, best (0) first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    TitlePrefix,
    WordPrefix,
    InTitle,
    Keyword,
}

/// The tier of `entry` for the folded, trimmed, non-empty `q`, or `None` for no match.
fn tier(entry: &SettingsEntry, q: &str) -> Option<Tier> {
    let title = entry.title.to_lowercase();
    if title.starts_with(q) {
        return Some(Tier::TitlePrefix);
    }
    if title.split(|c: char| !c.is_alphanumeric()).any(|w| !w.is_empty() && w.starts_with(q)) {
        return Some(Tier::WordPrefix);
    }
    if title.contains(q) {
        return Some(Tier::InTitle);
    }
    entry.keywords.iter().any(|k| k.to_lowercase().contains(q)).then_some(Tier::Keyword)
}

/// The entries `query` finds, best first (see the module doc). An empty query finds none.
pub fn rank<'a>(entries: &'a [SettingsEntry], query: &str) -> Vec<&'a SettingsEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(Tier, &SettingsEntry)> = entries.iter().filter_map(|e| tier(e, &q).map(|t| (t, e))).collect();
    // Stable: entries in one tier keep the order they came in.
    hits.sort_by_key(|(t, _)| *t);
    hits.into_iter().map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<SettingsEntry> {
        vec![
            SettingsEntry::setting("a-dark", "Dark mode", "Appearance").keywords(["night", "theme"]),
            SettingsEntry::setting("b-dock", "Show in Dock", "General"),
            SettingsEntry::page("c-appearance", "Appearance"),
            SettingsEntry::setting("d-accent", "Accent colour", "Appearance").keywords(["dark", "tint"]),
            SettingsEntry::setting("e-reduce", "Reduce motion", "Appearance"),
            SettingsEntry::setting("f-darken", "Darken on hover", "Appearance"),
            SettingsEntry::setting("g-sounds", "Sounds", "Notifications").keywords(["audio"]),
            SettingsEntry::page("h-notifications", "Notifications"),
        ]
    }

    fn ids(hits: Vec<&SettingsEntry>) -> Vec<&str> {
        hits.into_iter().map(|e| e.id.as_str()).collect()
    }

    #[test]
    fn blocks_settings_rank_orders_by_tier_then_by_the_entries_order() {
        let list = entries();
        // (query, ids): title prefix, word prefix, anywhere in the title, then keywords.
        let cases: [(&str, &[&str]); 9] = [
            ("dark", &["a-dark", "f-darken", "d-accent"]),
            ("mo", &["a-dark", "e-reduce"]),
            ("a", &["c-appearance", "d-accent", "a-dark", "f-darken", "h-notifications", "g-sounds"]),
            ("do", &["b-dock"]),
            ("o", &["f-darken", "a-dark", "b-dock", "d-accent", "e-reduce", "g-sounds", "h-notifications"]),
            ("audio", &["g-sounds"]),
            ("night", &["a-dark"]),
            ("zzz", &[]),
            ("theme", &["a-dark"]),
        ];
        for (query, want) in cases {
            assert_eq!(ids(rank(&list, query)), want, "query {query:?}");
        }
    }

    #[test]
    fn blocks_settings_rank_prefers_a_title_prefix_to_a_word_to_a_substring_to_a_keyword() {
        let list = vec![
            SettingsEntry::setting("kw", "Zebra", "").keywords(["note"]),
            SettingsEntry::setting("in", "Denote", ""),
            SettingsEntry::setting("word", "A note", ""),
            SettingsEntry::setting("pre", "Notes", ""),
        ];
        assert_eq!(ids(rank(&list, "note")), ["pre", "word", "in", "kw"]);
    }

    #[test]
    fn blocks_settings_rank_folds_case_and_trims_the_query() {
        let list = entries();
        for query in ["DARK", "dark", "  Dark  ", "\tdARk\n"] {
            assert_eq!(ids(rank(&list, query)), ["a-dark", "f-darken", "d-accent"], "query {query:?}");
        }
        let accented = vec![SettingsEntry::setting("x", "Écran", "")];
        assert_eq!(ids(rank(&accented, "éc")), ["x"]);
        assert_eq!(ids(rank(&accented, "ÉC")), ["x"]);
        let keyword = vec![SettingsEntry::setting("k", "Zebra", "").keywords(["Night"])];
        assert_eq!(ids(rank(&keyword, "nIGHT")), ["k"]);
    }

    #[test]
    fn blocks_settings_rank_an_empty_or_blank_query_matches_nothing() {
        let list = entries();
        for query in ["", " ", "   ", "\t\n"] {
            assert!(rank(&list, query).is_empty(), "query {query:?}");
        }
        assert!(rank(&[], "dark").is_empty());
    }

    #[test]
    fn blocks_settings_rank_a_word_is_a_run_of_letters_and_digits() {
        let list = vec![SettingsEntry::setting("a", "Wi-Fi (5GHz) sync", ""), SettingsEntry::setting("b", "Backup", "")];
        for (query, want) in [("fi", "a"), ("5g", "a"), ("sync", "a"), ("up", "b")] {
            let hits = rank(&list, query);
            assert_eq!(hits[0].id, want, "query {query:?}");
        }
        // The word tier is not the in-title tier: "fi" opens a word, "ghz" does not.
        let both = vec![SettingsEntry::setting("in", "Specific", ""), SettingsEntry::setting("word", "Wi-Fi", "")];
        assert_eq!(ids(rank(&both, "fi")), ["word", "in"]);
    }

    #[test]
    fn blocks_settings_rank_a_multi_word_query_matches_in_sequence() {
        let list = entries();
        assert_eq!(ids(rank(&list, "dark m")), ["a-dark"]);
        assert_eq!(ids(rank(&list, "mode dark")), Vec::<&str>::new());
    }

    #[test]
    fn blocks_settings_rank_gives_back_the_entries_themselves() {
        let list = entries();
        let hits = rank(&list, "sounds");
        assert!(std::ptr::eq(hits[0], &list[6]));
        assert_eq!(hits[0].kind, Kind::Setting);
    }

    #[test]
    fn blocks_settings_entry_builders_say_what_they_are() {
        let page = SettingsEntry::page("p", "About");
        assert_eq!((page.kind, page.location.as_str(), page.keywords.len()), (Kind::Page, "", 0));
        let setting = SettingsEntry::setting("s", "Theme", "Appearance").keywords(["dark"]);
        assert_eq!((setting.kind, setting.location.as_str()), (Kind::Setting, "Appearance"));
        assert_eq!(setting.keywords, ["dark"]);
    }
}
