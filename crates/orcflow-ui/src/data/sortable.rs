//! SortableList preset: rune-kit's [`SortableList`] with rows and group headings on the library's
//! tokens.
//!
//! The kit's list already is the behaviour (pointer drag with edge auto-scroll, keyboard
//! reordering by lift, move and drop with `Space` or `Enter`, `Up` and `Down`, `Escape`, direct
//! `Alt+Up` and `Alt+Down`, screen-reader actions and live announcements, moves across groups)
//! and the look of the drop line and the lifted row, which follow the theme's kit. It has no
//! style of its own: what a row looks like is its content, and the app keeps the order. So this
//! is thin too:
//!
//! - [`sortable_list`] is the kit's builder keyed and with the library's gaps ([`ROW_GAP`] between
//!   rows, [`GROUP_GAP`] between groups).
//! - [`sortable_row`] is a row's content: [`GRIP`], the label and an optional meta on the right,
//!   at the theme's density row height, in a hairline outline that turns to `layer1` under the
//!   pointer. The grip is the drag affordance: dragging starts from anywhere on the row, so it
//!   only says that the row moves.
//! - [`sortable_header`] is a group's heading, in the group role (11, medium) in the faint ink.
//!
//! The caller adds what is its own: `.state(..)` (the [`SortableState`](super::SortableState) in
//! its state), `.on_move(..)` where it applies the move to its order, `.label(..)`. Without
//! `.state(..)` the list draws and does not move (the gallery's specimen).
//!
//! The kit's [`SortableMove`] and [`SortableKeyboardMode`] are re-exported here so a view needs
//! no `rune_kit` of its own.
//!
//! ```ignore
//! sortable_list(t, "tasks")
//!     .label("Tasks")
//!     .items(s.tasks.iter().map(|task| SortableItem::new(&task.id, &task.title, sortable_row(t, &task.title, Some(&task.due)))))
//!     .state(&s.sortable, |s: &mut App| &mut s.sortable)
//!     .on_move(|s: &mut App, mv| {
//!         let task = s.tasks.remove(mv.from_index);
//!         s.tasks.insert(mv.to_index, task);
//!     })
//!     .build(t.k)
//! ```
//!
//! Each row is keyed `<key>-item-<id>` by the kit, a group `<key>-group-<id>` and its heading
//! `<key>-header-<id>`; the row's parts are `<key>-item-<id>-grip` and `-label`.

use rune::{El, icon, row, text};
pub use rune_kit::{SortableKeyboardMode, SortableMove};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme};
use crate::icons;

use super::{SortableItem, SortableList};

/// Between rows.
pub const ROW_GAP: f32 = SPACE.xs;
/// Between groups.
pub const GROUP_GAP: f32 = SPACE.md;
/// A row's grip: two chevrons, up and down.
pub const GRIP: &rune::Icon = &icons::CHEVRON_GRABBER_VERTICAL;

/// The kit's [`SortableList`] keyed `key`, with the library's gaps (see the module).
pub fn sortable_list<S: 'static>(key: impl Into<String>) -> SortableList<S> {
    SortableList::new(key).gap(ROW_GAP).group_gap(GROUP_GAP)
}

/// A row's content for [`SortableItem::new`]: the grip, `label` and, when there is one, `meta`
/// at the end (see the module).
pub fn sortable_row(t: Theme, label: &str, meta: Option<&str>) -> El {
    let m = t.metrics();
    let mut r = row()
        .w_full()
        .h(m.row_h)
        .px(SPACE.sm)
        .gap(SPACE.sm)
        .center_y()
        .radius(RADIUS.md)
        .border(t.hair, t.border_muted())
        .hover(t.p.layer1)
        .child(icon(GRIP, m.icon).key("grip").color(t.faint()).a11y_hidden())
        .child(t.typeset(TextRole::Row, label).key("label").grow(1.0).shrink().min_w(0.0).truncate().a11y_hidden());
    if let Some(meta) = meta {
        r = r.child(t.typeset(TextRole::Meta, meta).key("meta").a11y_hidden());
    }
    r
}

/// A group's heading for [`SortableGroup::header`](super::SortableGroup::header).
pub fn sortable_header(t: Theme, label: &str) -> El {
    text(label).font(t.font(TextRole::Group)).color(t.faint()).px(SPACE.sm).py(SPACE.xs)
}

/// A flat list's items from `(id, label, meta)`, each a [`sortable_row`]: what a specimen or a
/// plain list builds its items with.
pub fn sortable_items<'a>(
    t: Theme<'a>,
    rows: impl IntoIterator<Item = (&'a str, &'a str, Option<&'a str>)> + 'a,
) -> impl Iterator<Item = SortableItem> + 'a {
    rows.into_iter().map(move |(id, label, meta)| SortableItem::new(id, label, sortable_row(t, label, meta)))
}

#[cfg(test)]
mod tests {
    use super::super::{SortableGroup, SortableState};
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside};
    use crate::foundations::Density;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};

    /// The key the kit gives the item `id` of the list `list`.
    fn item_key(list: &str, id: &str) -> String {
        format!("{list}-item-{id}")
    }

    /// The room the list has in the tests.
    const ROOM: (f32, f32) = (320.0, 240.0);
    /// What the demo lists: an id, a title and a meta.
    const TASKS: [(&str, &str, Option<&str>); 3] =
        [("a", "Write the spec", Some("Mon")), ("b", "Review the patch", None), ("c", "Ship it", Some("Fri"))];

    struct Demo {
        t: Theme<'static>,
        order: Vec<usize>,
        sortable: SortableState,
        moves: Vec<SortableMove>,
    }

    impl Demo {
        fn ids(&self) -> Vec<&'static str> {
            self.order.iter().map(|&i| TASKS[i].0).collect()
        }
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let list = sortable_list("tasks")
            .label("Tasks")
            .items(sortable_items(s.t, s.order.iter().map(|&i| TASKS[i])))
            .state(&s.sortable, |s: &mut Demo| &mut s.sortable)
            .on_move_tx(|s: &mut Demo, mv, tx| {
                let moved = s.order.remove(mv.from_index);
                s.order.insert(mv.to_index, moved);
                s.moves.push(mv);
                tx.instant();
            })
            .build(s.t.k);
        col().size(ROOM.0, ROOM.1).child(list)
    }

    fn mounted(t: Theme<'static>) -> Runtime<Demo> {
        let state = Demo { t, order: vec![0, 1, 2], sortable: SortableState::new(), moves: Vec::new() };
        let mut rt = Runtime::new(state, view, ROOM, Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    fn press(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn data_sortable_the_gaps_are_the_librarys() {
        assert_eq!((ROW_GAP, GROUP_GAP), (SPACE.xs, SPACE.md));
        for t in both() {
            let rt = mounted(t);
            let slots: Vec<_> = TASKS.iter().map(|r| info(&rt, &item_key("tasks", r.0)).rect).collect();
            for w in slots.windows(2) {
                assert!((w[1][1] - (w[0][1] + w[0][3]) - ROW_GAP).abs() < 0.01, "{w:?}");
            }
        }
    }

    #[test]
    fn data_sortable_a_row_is_the_density_row_height_with_a_grip() {
        for t in both() {
            for density in [Density::Comfortable, Density::Compact] {
                let t = t.density(density);
                let rt = mounted(t);
                for r in TASKS {
                    let slot = info(&rt, &item_key("tasks", r.0));
                    assert_eq!(slot.rect[3], t.metrics().row_h, "{r:?}");
                }
            }
            let rt = mounted(t);
            assert_eq!(inside(&rt, &item_key("tasks", "a"), "grip").rect[2], t.metrics().icon, "the grip is an icon wide");
        }
    }

    #[test]
    fn data_sortable_a_mounted_list_is_a_named_list_of_listitems_with_their_places() {
        let rt = mounted(both()[0]);
        let list = info(&rt, "tasks");
        assert_eq!((list.role, list.label.as_deref()), ("list", Some("Tasks")));
        for (i, r) in TASKS.iter().enumerate() {
            let slot = info(&rt, &item_key("tasks", r.0));
            assert_eq!((slot.role, slot.label.as_deref()), ("listitem", Some(r.1)));
            let json = a11y(&rt, &item_key("tasks", r.0)).unwrap_or_default().to_string();
            assert!(json.contains(&format!("\"position\":{}", i + 1)), "{json}");
        }
    }

    #[test]
    fn data_sortable_a_row_without_meta_has_none() {
        let rt = mounted(both()[1]);
        assert!(inside(&rt, &item_key("tasks", "a"), "meta").rect[2] > 0.0);
        let b = item_key("tasks", "b");
        let has = rt.elements().iter().any(|e| e.key.as_deref() == Some("meta") && e.path.starts_with(&info(&rt, &b).path));
        assert!(!has, "row b has no meta");
    }

    #[test]
    fn data_sortable_a_keyboard_lift_move_and_drop_reorders_through_the_preset() {
        let mut rt = mounted(both()[0]);
        press(&mut rt, Key::Tab, Mods::default());
        press(&mut rt, Key::Text(" ".into()), Mods::default());
        assert_eq!(rt.state.sortable.keyboard_lifted_id(), Some("a"), "Space lifts the focused row");
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(rt.state.ids(), ["b", "a", "c"]);
        assert_eq!(rt.state.moves.len(), 1);
        let mv = &rt.state.moves[0];
        assert_eq!((mv.item_id.as_str(), mv.from_index, mv.to_index), ("a", 0, 1), "{mv:?}");
        assert!(rt.state.sortable.keyboard_lifted_id().is_none(), "dropped");
    }

    #[test]
    fn data_sortable_escape_puts_a_lifted_row_back_and_emits_no_move() {
        let mut rt = mounted(both()[0]);
        press(&mut rt, Key::Tab, Mods::default());
        press(&mut rt, Key::Text(" ".into()), Mods::default());
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Escape, Mods::default());
        assert_eq!(rt.state.ids(), ["a", "b", "c"]);
        assert!(rt.state.moves.is_empty());
    }

    #[test]
    fn data_sortable_alt_down_moves_the_focused_row_at_once() {
        let mut rt = mounted(both()[1]);
        press(&mut rt, Key::Tab, Mods::default());
        press(&mut rt, Key::Down, Mods { alt: true, ..Mods::default() });
        assert_eq!(rt.state.ids(), ["b", "a", "c"]);
        assert_eq!(rt.state.moves.len(), 1);
    }

    #[test]
    fn data_sortable_a_list_without_state_draws_and_does_not_move() {
        fn still(t: &Theme<'static>, _: &mut Cx<Theme<'static>>) -> El {
            col().size(ROOM.0, ROOM.1).child(sortable_list::<Theme<'static>>("still").items(sortable_items(*t, TASKS)).build(t.k))
        }
        let t = both()[0];
        let mut rt = Runtime::new(t, still, ROOM, Env::new(false, 2.0));
        rt.frame(0.0);
        let slot = info(&rt, &item_key("still", "a"));
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("still-item-a") && e.focusable), "no keyboard without state: {slot:?}");
    }

    #[test]
    fn data_sortable_a_group_heading_is_the_group_role_in_the_faint_ink() {
        let t = both()[0];
        fn grouped(s: &Demo, _: &mut Cx<Demo>) -> El {
            let group = SortableGroup::new("today", "Today").header(sortable_header(s.t, "Today")).items(sortable_items(s.t, TASKS));
            col().size(ROOM.0, ROOM.1).child(sortable_list::<Demo>("board").groups([group]).build(s.t.k))
        }
        let mut rt = Runtime::new(Demo { t, order: vec![0], sortable: SortableState::new(), moves: Vec::new() }, grouped, ROOM, Env::new(false, 2.0));
        rt.frame(0.0);
        assert_eq!(info(&rt, "board-group-today").role, "group");
        let header = info(&rt, "board-header-today").rect;
        assert!(header[3] > 2.0 * SPACE.xs && header[3] < t.metrics().row_h, "a line of 11 pt type with {} above and below: {header:?}", SPACE.xs);
    }
}
