//! ListItem: a two-line list row with a time that gives way to its actions on hover (hex's
//! `Item` and `item_body`).
//!
//! ```ignore
//! ListItem::new("take-4", "Standup notes").meta("Failed").meta_ink(t.tone(Tone::Danger).fg)
//!     .note("The microphone was unplugged").time("9:41").action(delete_button)
//!     .selected(open == 4).on_select(|s: &mut App, _| s.open(4)).build(t)
//! ```
//!
//! - **Look**: at least [`ITEM_H`] (52 pt, the metrics' `item_h`) tall, inset
//!   [`METRICS.row_px`](crate::foundations::METRICS) across and `SPACE.sm` down, on `RADIUS.md`. Line
//!   one is the title ([`TextRole::Strong`]) and the time on the right, tabular and faint, so the
//!   times line up down the list; line two the meta (muted, or `.meta_ink(..)` when it reports a
//!   state: Recording, Failed); line three an optional note (muted). A faint 16 pt `.icon(..)`
//!   may lead, in its own column so the title and the lines under it share one left edge.
//! - **Hover**: the row is a hover group. The time and the `.action(..)`s share one spot: the time
//!   fades out as the actions fade in (the pointer over the row, or keyboard focus on it), in the
//!   time's place at the first line's end, so nothing reflows. Without actions the time stays.
//!   The actions are the caller's controls: key and name them. They are **pointer shortcuts**: the
//!   row makes them no tab stop, so the arrows of a [`SourceList`](super::source_list::SourceList)
//!   move between rows and not into their buttons; the app offers the same actions elsewhere (a
//!   menu, the detail beside the list).
//! - **Named once**: the row is a `listitem` named by its title and described by its meta, note
//!   and time; those texts and the icon are out of the accessibility tree.
//! - **Selected** takes `layer_02`; **selecting** happens on pointer down, instantly, and by Enter
//!   or Space, as [`ListRow`](super::list_row::ListRow) does. In a
//!   [`SourceList`](super::source_list::SourceList) the selected row is the one Tab enters at.
//!
//! Keys: `<key>` is the row; parts are `<key>-icon`, `-words`, `-top`, `-title`, `-end` (what
//! holds the time and the actions), `-time`, `-actions`, `-meta` and `-note`.

use rune::{Align, Color, El, Icon, Tx, col, el, icon, row};

use super::list_row::{LINES_GAP, Press, part, select_on_press, surface};
use crate::foundations::{METRICS, SPACE, TextRole, Theme};

/// The row's least height: the metrics' `item_h`, whatever the density.
pub const ITEM_H: f32 = METRICS.item_h;
/// A leading icon's size.
const ICON: f32 = METRICS.icon;
/// Between the icon column and the words: the metrics' icon column less the icon.
const ICON_GAP: f32 = METRICS.icon_lead - METRICS.icon;
/// Between the title and the time or actions.
const TOP_GAP: f32 = SPACE.md;
/// Between the actions.
const ACTIONS_GAP: f32 = SPACE.xxs;

/// `ListItem::new("take-4", "Standup notes").time("9:41").selected(true).build(t)`.
pub struct ListItem {
    key: String,
    title: String,
    meta: Option<String>,
    meta_ink: Option<Color>,
    note: Option<String>,
    time: Option<String>,
    actions: Vec<El>,
    icon: Option<&'static Icon>,
    selected: bool,
    select: Option<Press>,
}

impl ListItem {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            meta: None,
            meta_ink: None,
            note: None,
            time: None,
            actions: Vec::new(),
            icon: None,
            selected: false,
            select: None,
        }
    }

    /// The line under the title: what the item is, or the state it is in.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The meta line's ink when it reports a state (a tone's `fg`); muted unless set.
    pub fn meta_ink(mut self, ink: Color) -> Self {
        self.meta_ink = Some(ink);
        self
    }

    /// A muted line under the meta (a failure's reason).
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The short value at the title line's end (a time, a duration), tabular and faint.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// A control that takes the time's place while the row is hovered. It is a pointer shortcut
    /// and takes no focus (the row makes it so).
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Several actions, in order.
    pub fn actions(mut self, actions: impl IntoIterator<Item = El>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// A faint 16 pt glyph before the words.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether this is the app's selected item: the one Tab enters a source list at.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The row pressed (pointer down, Enter or Space): `f` stores the choice in the app's state.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.select = Some(select_on_press(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;
        let described = [self.meta.as_deref(), self.note.as_deref(), self.time.as_deref()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

        let title = t.typeset(TextRole::Strong, self.title.clone()).key(part(&key, "title")).grow(1.0).shrink().truncate().a11y_hidden();
        let mut top = row().key(part(&key, "top")).gap(TOP_GAP).center_y().child(title);
        let time = self.time.map(|time| {
            t.typeset(TextRole::Meta, time).font(t.tabular(t.font(TextRole::Meta))).key(part(&key, "time")).align(Align::End).a11y_hidden()
        });
        if self.actions.is_empty() {
            top = top.children(time);
        } else {
            // The time and the actions share one spot: the time is what lays it out, the
            // actions are pinned over it, so swapping them reflows nothing. With no time, the
            // actions lay the spot out themselves.
            let actions = row()
                .key(part(&key, "actions"))
                .gap(ACTIONS_GAP)
                .center_y()
                .group_opacity(0.0, 1.0)
                .children(self.actions.into_iter().map(|a| a.focusable(false)));
            let end = el().key(part(&key, "end"));
            let end = match time {
                Some(time) => end.child(time.group_opacity(1.0, 0.0)).child(actions.pin(None, Some(0.0), Some(0.0), Some(0.0))),
                None => end.child(actions),
            };
            top = top.child(end);
        }

        let mut words = col().key(part(&key, "words")).gap(LINES_GAP).grow(1.0).shrink().min_w(0.0).child(top);
        if let Some(meta) = self.meta {
            let ink = self.meta_ink.unwrap_or(t.muted());
            words = words.child(t.typeset(TextRole::Meta, meta).color(ink).key(part(&key, "meta")).truncate().a11y_hidden());
        }
        if let Some(note) = self.note {
            words = words.child(t.typeset(TextRole::Meta, note).color(t.muted()).key(part(&key, "note")).truncate().a11y_hidden());
        }

        let mut item = row().key(key.clone()).role("listitem").label(self.title).min_h(ITEM_H).gap(ICON_GAP).items_start().hover_group();
        if !described.is_empty() {
            item = item.description(described);
        }
        if let Some(glyph) = self.icon {
            // Its own column, centred on the title's line, so the title and the lines under it
            // share one left edge.
            item = item.child(
                el().key(part(&key, "icon"))
                    .w(ICON)
                    .h(t.font(TextRole::Strong).line_px())
                    .center()
                    .a11y_hidden()
                    .child(icon(glyph, ICON).color(c.icon_faint)),
            );
        }
        let item = surface(t, item.child(words), self.selected).px(METRICS.row_px);
        match self.select {
            Some(select) => select(item, self.selected),
            None => item,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::list_row::PY;
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, info, mount};
    use crate::foundations::{RADIUS, Tone};
    use crate::icons;
    use rune::{Key, KeyEvent, Mods};

    const WIDTH: f32 = 300.0;

    fn bare(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes").build(t).w(WIDTH)
    }

    fn full(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes")
            .meta("Failed")
            .meta_ink(t.tone(Tone::Danger).fg)
            .note("The microphone was unplugged")
            .time("9:41")
            .build(t)
            .w(WIDTH)
    }

    fn two_lines(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes").meta("Recording").time("9:41").build(t).w(WIDTH)
    }

    fn with_actions(t: Theme<'static>) -> El {
        let del = el().key("i-del").size(28.0, 28.0).role("button").label("Delete").focusable(true);
        let copy = el().key("i-copy").size(28.0, 28.0).role("button").label("Copy").focusable(true);
        ListItem::new("i", "Standup notes").meta("Done").time("9:41").actions([copy, del]).build(t).w(WIDTH)
    }

    fn with_icon(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes").meta("Done").icon(&icons::BULLET_LIST).build(t).w(WIDTH)
    }

    fn pressable(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes").on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("select")).build(t).w(WIDTH)
    }

    fn chosen(t: Theme<'static>) -> El {
        ListItem::new("i", "Standup notes").selected(true).on_select(|s: &mut Mounted, _: &mut Tx| s.log.push("select")).build(t).w(WIDTH)
    }

    #[test]
    fn data_list_item_is_a_listitem_named_by_its_title_and_described_by_the_rest() {
        let rt = mount(both()[0], full);
        let r = info(&rt, "i");
        assert_eq!((r.role, r.label.as_deref()), ("listitem", Some("Standup notes")));
        assert_eq!(r.description.as_deref(), Some("Failed · The microphone was unplugged · 9:41"));
        let node = a11y(&rt, "i").unwrap_or_default();
        assert_eq!(node["name"], "Standup notes");
        assert_eq!(node.to_string().matches("Standup notes").count(), 1, "the title is the name once: {node}");
        for part in ["title", "meta", "note", "time"] {
            assert!(a11y(&rt, &format!("i-{part}")).is_none(), "{part} is out of the tree");
        }
        let rt = mount(both()[0], with_icon);
        assert!(a11y(&rt, "i-icon").is_none());
    }

    #[test]
    fn data_list_item_is_52_tall_at_least_and_a_note_makes_it_taller() {
        for t in both() {
            let rt = mount(t, bare);
            assert_eq!(info(&rt, "i").rect[3], ITEM_H);
            assert_eq!(ITEM_H, 52.0);
            let rt = mount(t, two_lines);
            assert_eq!(info(&rt, "i").rect[3], ITEM_H);
            let rt = mount(t, full);
            let (r, title, note) = (info(&rt, "i"), info(&rt, "i-title"), info(&rt, "i-note"));
            assert!(r.rect[3] > ITEM_H, "three lines outgrow the least height");
            assert_eq!(r.rect[3], PY * 2.0 + (note.rect[1] + note.rect[3] - title.rect[1]), "the lines and the row's inset");
            assert_eq!(r.radius, RADIUS.md);
        }
    }

    #[test]
    fn data_list_item_lines_time_and_inks() {
        for t in both() {
            let rt = mount(t, full);
            let (r, title, time, meta, note) = (info(&rt, "i"), info(&rt, "i-title"), info(&rt, "i-time"), info(&rt, "i-meta"), info(&rt, "i-note"));
            assert_eq!(title.rect[0] - r.rect[0], METRICS.row_px);
            assert_eq!(time.rect[0] + time.rect[2] + METRICS.row_px, r.rect[0] + r.rect[2], "the time ends on the row's inset");
            assert!(title.rect[0] + title.rect[2] <= time.rect[0] - TOP_GAP + 0.01, "the title gives way to the time");
            assert_eq!(meta.rect[0], title.rect[0]);
            assert_eq!(meta.rect[1] - (title.rect[1] + title.rect[3]), LINES_GAP);
            assert_eq!(note.rect[1] - (meta.rect[1] + meta.rect[3]), LINES_GAP);
            assert_eq!(title.text_color, Some(t.text()));
            assert_eq!(time.text_color, Some(t.faint()));
            assert_eq!(meta.text_color, Some(t.tone(Tone::Danger).fg), "the state's ink");
            assert_eq!(note.text_color, Some(t.muted()));
            assert!(title.truncate && meta.truncate && note.truncate);
            let rt = mount(t, two_lines);
            assert_eq!(info(&rt, "i-meta").text_color, Some(t.muted()), "muted unless a state says otherwise");
        }
    }

    #[test]
    fn data_list_item_leading_icon_has_its_own_column() {
        for t in both() {
            let rt = mount(t, with_icon);
            let (r, ic, title, meta) = (info(&rt, "i"), info(&rt, "i-icon"), info(&rt, "i-title"), info(&rt, "i-meta"));
            assert_eq!(ic.rect[2], ICON);
            assert_eq!(ic.rect[0] - r.rect[0], METRICS.row_px);
            assert_eq!(title.rect[0], r.rect[0] + METRICS.row_px + METRICS.icon_lead, "the words follow the icon column");
            assert_eq!(meta.rect[0], title.rect[0], "the title and the lines under it share a left edge");
        }
    }

    #[test]
    fn data_list_item_hover_swaps_the_time_for_its_actions_without_reflow() {
        for t in both() {
            let mut rt = mount(t, with_actions);
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            let before = (info(&rt, "i").rect, info(&rt, "i-end").rect, info(&rt, "i-title").rect, info(&rt, "i-time").rect);
            assert_eq!((info(&rt, "i-time").opacity, info(&rt, "i-actions").opacity), (1.0, 0.0), "at rest: the time");
            let r = before.0;
            rt.pointer_move(r[0] + 20.0, r[1] + 10.0);
            for _ in 0..60 {
                rt.frame(1.0 / 60.0);
            }
            assert_eq!((info(&rt, "i-time").opacity, info(&rt, "i-actions").opacity), (0.0, 1.0), "hovered: the actions");
            let after = (info(&rt, "i").rect, info(&rt, "i-end").rect, info(&rt, "i-title").rect, info(&rt, "i-time").rect);
            assert_eq!(before, after, "nothing reflows");
            let (actions, del, copy, time) = (info(&rt, "i-actions"), info(&rt, "i-del"), info(&rt, "i-copy"), info(&rt, "i-time"));
            assert!(!del.focusable && !copy.focusable, "pointer shortcuts: keys move between rows");
            assert!(copy.rect[0] < del.rect[0], "in the caller's order");
            assert_eq!(actions.rect[0] + actions.rect[2], time.rect[0] + time.rect[2], "ending where the time ends");
            let (mid_a, mid_t) = (del.rect[1] + del.rect[3] / 2.0, time.rect[1] + time.rect[3] / 2.0);
            assert!((mid_a - mid_t).abs() <= 0.5, "centred on the first line: {mid_a} vs {mid_t}");
            assert_eq!(del.rect[0] - (copy.rect[0] + copy.rect[2]), ACTIONS_GAP);
        }
    }

    fn actions_alone(t: Theme<'static>) -> El {
        let del = el().key("i-del").size(28.0, 28.0).role("button").label("Delete");
        ListItem::new("i", "Standup notes").meta("Done").actions([del]).build(t).w(WIDTH)
    }

    /// With no time to stand in for, the actions take their own room at the row's end (shown
    /// on hover all the same), centred on the first line.
    #[test]
    fn data_list_item_actions_without_a_time_take_their_own_room() {
        for t in both() {
            let rt = mount(t, actions_alone);
            let (r, del, title) = (info(&rt, "i"), info(&rt, "i-del"), info(&rt, "i-title"));
            assert_eq!(del.rect[2], 28.0, "{del:?}");
            assert_eq!(del.rect[0] + del.rect[2] + METRICS.row_px, r.rect[0] + r.rect[2], "at the row's end");
            assert!(title.rect[0] + title.rect[2] <= del.rect[0], "the title gives way");
            assert_eq!(info(&rt, "i-actions").opacity, 0.0, "hidden until hovered");
        }
    }

    #[test]
    fn data_list_item_without_actions_the_time_stays_on_hover() {
        let mut rt = mount(both()[0], full);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("i-actions")));
        let r = info(&rt, "i").rect;
        rt.pointer_move(r[0] + 20.0, r[1] + 10.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(info(&rt, "i-time").opacity, 1.0);
    }

    #[test]
    fn data_list_item_selected_takes_layer_02_and_presses_select_at_once() {
        for t in both() {
            let rt = mount(t, bare);
            assert_eq!(info(&rt, "i").fill, Color::TRANSPARENT);
            let rt = mount(t, chosen);
            assert_eq!(info(&rt, "i").fill, t.k.c.layer_02);
            assert!(info(&rt, "i").item_selected);
            let mut rt = mount(t, pressable);
            let r = info(&rt, "i").rect;
            rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
            rt.frame(0.0);
            rt.pointer_up(r[0] + 4.0, r[1] + 4.0);
            rt.frame(0.0);
            assert_eq!(rt.state.log, ["select"], "once, on the way down");
            rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
            rt.frame(0.0);
            rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
            rt.frame(0.0);
            assert_eq!(rt.state.log, ["select", "select"]);
        }
    }

    #[test]
    fn data_list_item_a_press_on_the_selected_item_runs_nothing() {
        let mut rt = mount(both()[0], chosen);
        let r = info(&rt, "i").rect;
        rt.pointer_down(r[0] + 4.0, r[1] + 4.0);
        rt.frame(0.0);
        assert!(rt.state.log.is_empty());
    }
}
