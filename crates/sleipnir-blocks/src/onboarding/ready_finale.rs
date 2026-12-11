//! ReadyFinale: the flow's last screen (hex's "Hex is ready").
//!
//! ```ignore
//! ReadyFinale::new("ready", "Sleipnir")
//!     .mark(logo)
//!     .hint("Press ⌥ Space anywhere to begin.")
//!     .place(&icons::WINDOW_CURSOR, "Menu bar", "Click the icon at the top right.")
//!     .place(&icons::KEYBOARD, "Shortcut", "Press ⌥ Space from any app.")
//!     .build(t)
//! ```
//!
//! - **Mark**: the `.mark` slot above everything, centred and decorative (hidden from
//!   assistive technology; the title says whose finale it is).
//! - **Title**: "{app} is ready" from the catalogue (`blocks.onboarding.ready`), in the step
//!   heading's [`title_style`](super::step_heading::title_style) as a level-1 heading.
//! - **Hint**: `.hint(text)`, one muted line under the title.
//! - **Places**: `.place(icon, title, detail)` rows in the permission step's card, under the
//!   catalogue's "Where to find it" label (`blocks.onboarding.lives`); left out with no places.
//! - **Accessibility**: the places are a `list` named by that label, each a `listitem` named by
//!   its title and described by its detail.
//!
//! Keyed `<key>`; parts `<key>-mark`, `<key>-title`, `<key>-hint`, `<key>-lives` (the label),
//! the card `<key>-list` and its rows `<key>-place-<i>`.

use rune::{Align, El, Icon, col, el};
use sleipnir_i18n::t;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

use super::permission_step::{CARD_W, card, card_row};
use super::step_heading::{lead_style, title_text};

/// Between the mark, the copy and the places.
const GAP: f32 = SPACE.xl;
/// Between the title and the hint.
const COPY_GAP: f32 = SPACE.sm;
/// Between the places' label and their card.
const LABEL_GAP: f32 = SPACE.sm;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

struct Place {
    icon: &'static Icon,
    title: String,
    detail: String,
}

/// `ReadyFinale::new("ready", "Sleipnir").mark(logo).hint("..").place(..).build(t)`.
pub struct ReadyFinale {
    key: String,
    app: String,
    mark: Option<El>,
    hint: Option<String>,
    places: Vec<Place>,
}

impl ReadyFinale {
    pub fn new(key: impl Into<String>, app_name: impl Into<String>) -> Self {
        Self { key: key.into(), app: app_name.into(), mark: None, hint: None, places: Vec::new() }
    }

    /// The logo or mark above the title.
    pub fn mark(mut self, el: El) -> Self {
        self.mark = Some(el);
        self
    }

    /// One line under the title ("Hold ⌥ anywhere, then talk.").
    pub fn hint(mut self, s: impl Into<String>) -> Self {
        self.hint = Some(s.into());
        self
    }

    /// A place the app lives: its icon, a title and one line about it.
    pub fn place(mut self, icon: &'static Icon, title: impl Into<String>, detail: impl Into<String>) -> Self {
        self.places.push(Place { icon, title: title.into(), detail: detail.into() });
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut copy = col().key(part(&key, "copy")).items_center().gap(COPY_GAP).child(title_text(
            t,
            part(&key, "title"),
            t!("blocks.onboarding.ready", app = self.app),
        ));
        if let Some(hint) = self.hint {
            copy = copy.child(t.typeset(TextRole::Body, hint).key(part(&key, "hint")).font(lead_style()).color(t.muted()).align(Align::Center));
        }
        let mut e = col().key(key.clone()).items_center().gap(GAP);
        if let Some(mark) = self.mark {
            e = e.child(el().key(part(&key, "mark")).a11y_hidden().child(mark));
        }
        e = e.child(copy);
        if !self.places.is_empty() {
            let label = t!("blocks.onboarding.lives");
            let rows = self
                .places
                .into_iter()
                .enumerate()
                .map(|(i, p)| card_row(t, part(&key, &format!("place-{i}")), p.icon, &p.title, &p.detail, None))
                .collect();
            let lives = col()
                .key(part(&key, "lives"))
                .w_full()
                .max_w(CARD_W)
                .gap(LABEL_GAP)
                .child(t.typeset(TextRole::Label, label).key(part(&key, "lives-label")).a11y_hidden())
                .child(card(t, &key, label, rows));
            e = e.child(lives);
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::{a11y, both, info, mount};
    use sleipnir_ui::icons;

    fn finale(t: Theme<'static>) -> El {
        ReadyFinale::new("ready", "Sleipnir")
            .mark(el().key("logo").size(64.0, 64.0))
            .hint("Press ⌥ Space anywhere to begin.")
            .place(&icons::WINDOW_CURSOR, "Menu bar", "Click the icon at the top right.")
            .place(&icons::KEYBOARD, "Shortcut", "Press ⌥ Space from any app.")
            .build(t)
    }

    fn bare(t: Theme<'static>) -> El {
        ReadyFinale::new("ready", "Sleipnir").build(t)
    }

    #[test]
    fn blocks_ready_finale_title_names_the_app_as_a_level_one_heading() {
        for t in both() {
            let rt = mount(t, finale);
            let title = info(&rt, "ready-title");
            assert_eq!((title.role, title.text.as_deref()), ("heading", Some("Sleipnir is ready")));
            let node = a11y(&rt, "ready-title").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("Sleipnir is ready"), "{node}");
        }
    }

    #[test]
    fn blocks_ready_finale_stacks_mark_title_hint_and_places_centred() {
        for t in both() {
            let rt = mount(t, finale);
            let (mark, title, hint, lives) = (info(&rt, "ready-mark"), info(&rt, "ready-title"), info(&rt, "ready-hint"), info(&rt, "ready-lives"));
            assert!(mark.rect[1] + mark.rect[3] <= title.rect[1], "the mark above the title");
            assert!(title.rect[1] + title.rect[3] <= hint.rect[1], "the hint under it");
            assert!(hint.rect[1] + hint.rect[3] <= lives.rect[1], "the places last");
            assert_eq!(hint.text_color, Some(t.muted()));
            let root = info(&rt, "ready");
            let mid = |r: [f32; 4]| r[0] + r[2] / 2.0;
            for e in [&mark, &title, &hint, &lives] {
                assert!((mid(e.rect) - mid(root.rect)).abs() < 1.0);
            }
            assert!(a11y(&rt, "ready-mark").is_none(), "the mark is decoration");
        }
    }

    #[test]
    fn blocks_ready_finale_places_are_a_list_under_where_to_find_it() {
        for t in both() {
            let rt = mount(t, finale);
            let list = info(&rt, "ready-list");
            assert_eq!((list.role, list.label.as_deref()), ("list", Some("Where to find it")));
            assert_eq!(info(&rt, "ready-lives-label").text.as_deref(), Some("Where to find it"));
            for (i, title) in ["Menu bar", "Shortcut"].into_iter().enumerate() {
                let row = info(&rt, &format!("ready-place-{i}"));
                assert_eq!((row.role, row.label.as_deref()), ("listitem", Some(title)));
            }
            let node = a11y(&rt, "ready-place-1").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("Press ⌥ Space from any app."), "{node}");
        }
    }

    #[test]
    fn blocks_ready_finale_without_places_or_a_hint_is_the_title_alone() {
        let rt = mount(both()[0], bare);
        for key in ["ready-mark", "ready-hint", "ready-lives", "ready-list"] {
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some(key)), "{key}");
        }
        assert_eq!(info(&rt, "ready-title").text.as_deref(), Some("Sleipnir is ready"));
    }
}
