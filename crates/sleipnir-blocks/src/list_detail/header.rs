//! DetailHeader: the head of a detail pane: a title, a meta line and quiet icon actions at its
//! trailing top corner (hex's `card_header`).
//!
//! ```ignore
//! DetailHeader::new("note-head", "Standup notes")
//!     .meta("Today · 12 min")
//!     .action(&icons::COPY, "Copy", |s: &mut App, _: &mut Tx| s.copy())
//!     .action(&icons::TRASH, "Delete", |s: &mut App, _: &mut Tx| s.delete())
//!     .build(t)
//! ```
//!
//! - **Title**: a [`TextRole::Headline`] heading (level 2) that wraps over as many lines as it
//!   needs, in the room the actions leave.
//! - **Meta**: one muted [`TextRole::Description`] line under the title, truncated when it runs
//!   out of room. Optional: without it the title stands alone.
//! - **Actions**: each a ghost [`IconButton`] on the muted ink at the kit's small size, in a row
//!   [`ACTIONS_GAP`] apart at the header's trailing top corner (the leading corner under a
//!   right-to-left locale: the row mirrors). The row is as tall as the title's first line and
//!   centres on it, so the buttons share the title's centre line however long the title runs.
//!   [`action`](DetailHeader::action) takes the (icon, label, callback) triple and builds the
//!   button, named by its label (also its tooltip); [`action_el`](DetailHeader::action_el)
//!   takes a control the caller built (a menu's trigger, say): name it, as every control.
//! - **Accessibility**: the title is the heading, named by its text; each action is a `button`
//!   named by its label. Icons are hidden.
//!
//! Keyed `<key>`; parts `<key>-words`, `-title`, `-meta` and `-actions`, the triple-built
//! buttons `<key>-action-<i>` (`i` counting from 0 in the order given, caller-built controls
//! included: key those as you like).

use rune::{El, Icon, Tx, col, row};
use rune_kit::{Acts, ControlSize, IconButton, IconButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

/// Between a title and the meta line under it.
const META_GAP: f32 = SPACE.xs;
/// Between the words and the actions, and between actions.
const WORDS_GAP: f32 = SPACE.md;
/// Between the actions.
pub const ACTIONS_GAP: f32 = SPACE.xxs;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// What the actions' row holds, in order.
enum Action {
    /// A ghost icon button built at `build`.
    Icon { icon: &'static Icon, label: String, acts: Acts },
    /// A control the caller built.
    Built(El),
}

/// `DetailHeader::new("head", "Title").meta("Today").action(&icons::COPY, "Copy", f).build(t)`.
pub struct DetailHeader {
    key: String,
    title: String,
    meta: Option<String>,
    actions: Vec<Action>,
}

impl DetailHeader {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), meta: None, actions: Vec::new() }
    }

    /// The muted line under the title (a date, a duration, a state).
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A quiet icon action named `label`, running `f` on press.
    pub fn action<S: 'static>(mut self, icon: &'static Icon, label: impl Into<String>, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let mut acts = Acts::new();
        acts.press_tx(f);
        self.actions.push(Action::Icon { icon, label: label.into(), acts });
        self
    }

    /// A control the caller built, after the actions given so far. Key it and name it.
    pub fn action_el(mut self, control: El) -> Self {
        self.actions.push(Action::Built(control));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut words = col()
            .key(part(&key, "words"))
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(META_GAP)
            .child(t.typeset(TextRole::Headline, self.title).key(part(&key, "title")).role("heading").level(2).wrap());
        if let Some(meta) = self.meta {
            words = words.child(t.typeset(TextRole::Description, meta).key(part(&key, "meta")).truncate());
        }
        let mut head = row().key(key.clone()).w_full().gap(WORDS_GAP).items_start().child(words);
        if !self.actions.is_empty() {
            let line = t.font(TextRole::Headline).line_px();
            let buttons = self.actions.into_iter().enumerate().map(|(i, action)| match action {
                Action::Icon { icon, label, acts } => {
                    let button = IconButton::new(icon).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(label).build(t.k);
                    acts.apply(button, true).key(format!("{key}-action-{i}"))
                }
                Action::Built(control) => control,
            });
            head = head.child(row().key(part(&key, "actions")).h(line).gap(ACTIONS_GAP).center_y().children(buttons));
        }
        head
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use sleipnir_ui::icons;

    const LONG: &str = "A title long enough to run past the room the two actions leave it, so it wraps onto a second line";

    fn full(t: Theme<'static>) -> El {
        DetailHeader::new("h", "Standup notes")
            .meta("Today · 12 min")
            .action(&icons::COPY, "Copy", |s: &mut Mounted, _: &mut Tx| s.log.push("copy"))
            .action(&icons::TRASH, "Delete", |s: &mut Mounted, _: &mut Tx| s.log.push("delete"))
            .build(t)
            .w(360.0)
    }

    fn bare(t: Theme<'static>) -> El {
        DetailHeader::new("h", "Standup notes").build(t).w(360.0)
    }

    fn long(t: Theme<'static>) -> El {
        DetailHeader::new("h", LONG)
            .meta("Today · 12 min")
            .action(&icons::COPY, "Copy", |_: &mut Mounted, _: &mut Tx| {})
            .action(&icons::TRASH, "Delete", |_: &mut Mounted, _: &mut Tx| {})
            .build(t)
            .w(360.0)
    }

    fn mixed(t: Theme<'static>) -> El {
        let own = rune::el().key("own").role("button").label("More").size(24.0, 24.0).focusable(true);
        DetailHeader::new("h", "Notes").action(&icons::COPY, "Copy", |_: &mut Mounted, _: &mut Tx| {}).action_el(own).build(t).w(360.0)
    }

    fn mid(r: [f32; 4]) -> f32 {
        r[1] + r[3] / 2.0
    }

    #[test]
    fn blocks_detail_header_is_a_level_two_heading_over_a_muted_meta_line() {
        for t in both() {
            let rt = mount(t, full);
            let (title, meta) = (info(&rt, "h-title"), info(&rt, "h-meta"));
            let node = a11y(&rt, "h-title").unwrap_or_default();
            assert_eq!(
                (node["role"].as_str(), node["level"].as_u64(), node["name"].as_str()),
                (Some("heading"), Some(2), Some("Standup notes")),
                "{node}"
            );
            assert_eq!((title.text_color, meta.text_color), (Some(t.text()), Some(t.muted())));
            assert_eq!(meta.rect[0], title.rect[0], "one left edge");
            assert!(meta.rect[1] >= title.rect[1] + title.rect[3], "the meta is under the title");
        }
    }

    #[test]
    fn blocks_detail_header_without_a_meta_line_or_actions_is_the_title_alone() {
        let rt = mount(both()[0], bare);
        assert!(rt.elements().iter().all(|e| !matches!(e.key.as_deref(), Some("h-meta" | "h-actions"))), "no meta, no actions row");
        assert!(info(&rt, "h").rect[3] >= info(&rt, "h-title").rect[3]);
    }

    #[test]
    fn blocks_detail_header_actions_are_named_ghost_buttons_at_the_trailing_corner() {
        for t in both() {
            let mut rt = mount(t, full);
            let (head, copy, delete) = (info(&rt, "h"), info(&rt, "h-action-0"), info(&rt, "h-action-1"));
            let names: Vec<_> = ["h-action-0", "h-action-1"]
                .iter()
                .map(|k| a11y(&rt, k).map(|n| (n["role"].as_str().map(str::to_owned), n["name"].as_str().map(str::to_owned))))
                .collect();
            assert_eq!(
                names,
                [Some((Some("button".into()), Some("Copy".into()))), Some((Some("button".into()), Some("Delete".into())))],
                "one name each, the label"
            );
            assert!(copy.rect[0] + copy.rect[2] <= delete.rect[0], "in the order given");
            assert!((delete.rect[0] + delete.rect[2] - (head.rect[0] + head.rect[2])).abs() < 0.5, "the last ends on the header's trailing edge");
            assert!(info(&rt, "h-title").rect[0] + info(&rt, "h-title").rect[2] <= copy.rect[0], "the words give way to the actions");
            click(&mut rt, "h-action-1");
            click(&mut rt, "h-action-0");
            assert_eq!(rt.state.log, ["delete", "copy"]);
        }
    }

    #[test]
    fn blocks_detail_header_actions_centre_on_the_titles_first_line_however_long_it_runs() {
        for t in both() {
            for view in [full as fn(Theme<'static>) -> El, long] {
                let rt = mount(t, view);
                let (title, copy) = (info(&rt, "h-title"), info(&rt, "h-action-0"));
                let line = t.font(TextRole::Headline).line_px();
                assert!((mid(copy.rect) - (title.rect[1] + line / 2.0)).abs() < 0.5, "on the first line's centre: {:?} {:?}", copy.rect, title.rect);
            }
        }
    }

    #[test]
    fn blocks_detail_header_a_long_title_wraps_inside_the_room_the_actions_leave() {
        let rt = mount(both()[0], long);
        let (head, title, copy) = (info(&rt, "h"), info(&rt, "h-title"), info(&rt, "h-action-0"));
        assert!(title.wrap && title.rect[3] > info(&mount(both()[0], full), "h-title").rect[3] * 1.5, "several lines");
        assert!(title.rect[0] + title.rect[2] <= copy.rect[0], "clear of the actions");
        assert!(head.rect[3] >= title.rect[3] + info(&rt, "h-meta").rect[3], "the header holds the title and the meta");
    }

    #[test]
    fn blocks_detail_header_a_caller_built_control_joins_the_row_after_the_given_ones() {
        let rt = mount(both()[1], mixed);
        let (copy, own) = (info(&rt, "h-action-0"), inside(&rt, "h-actions", "own"));
        assert!(copy.rect[0] + copy.rect[2] <= own.rect[0], "after the one before it");
        assert_eq!(a11y(&rt, "own").unwrap_or_default()["name"], "More");
    }
}
