//! PermissionStep: rows asking for what the app needs (hex's permissions step).
//!
//! ```ignore
//! PermissionStep::new("perms", "Allow what Sleipnir needs")
//!     .lead("You can change these later in System Settings.")
//!     .row(PermissionRow::new("mic", &icons::WAVEFORM, "Microphone", "To hear you.", s.mic))
//!     .row(PermissionRow::new("keys", &icons::KEYBOARD, "Accessibility", "To type for you.", s.keys))
//!     .on_allow(|s: &mut App, id, _| s.ask(id))
//!     .build(t)
//! ```
//!
//! - **Heading**: a [`StepHeading`] keyed `<key>-heading`, of the title `new` takes.
//! - **Rows**: in a card on `bg_base` with a hairline edge and [`RADIUS`]`.lg` corners, a
//!   hairline between rows. A row is a leading icon, a title over a wrapped description (long
//!   words, other languages wrap in the row), and the library's
//!   [`PermissionControl`] in its [`Permission`] state: Allow → Waiting → Allowed.
//! - **State is the app's**: the step shows the state it is given, and `on_allow(state, id,
//!   tx)` runs when a control that can be pressed (Allow, and the retry states) is.
//! - **Accessibility**: the card is a `list` named by the title; each row a `listitem` named by
//!   its title and described by its description, holding its control (a `button`, or a
//!   `status` once asked). Icons and texts are hidden.
//!
//! Keyed `<key>`; rows `<key>-row-<id>` with their control `<key>-row-<id>-control`, so no id
//! takes the card's keys: `<key>-list`, its rules `<key>-rule-<i>`. An id given twice keeps its
//! first row; as with every keyed part, an id ending `-control` can meet another row's control.

use std::rc::Rc;

use rune::{El, Icon, Tx, col, el, icon, row};
use sleipnir_ui::feedback::permission::{Permission, PermissionControl};
use sleipnir_ui::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme};

use super::step_heading::StepHeading;

/// The card's width ceiling, and its rows' sides and gaps.
pub const CARD_W: f32 = 480.0;
const ROW_PX: f32 = SPACE.lg;
const ROW_PY: f32 = SPACE.sm;
const ROW_GAP: f32 = SPACE.md;
const COPY_GAP: f32 = SPACE.xxs;
/// The row's leading icon.
const ICON: f32 = METRICS.icon;
/// Between the heading and the card.
const STEP_GAP: f32 = SPACE.xl;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// What a card of rows looks like on `bg_deep`: raised on `bg_base`, a hairline edge, a hairline
/// between rows. Shared with the finale's "where it lives" card.
pub(super) fn card(t: Theme, key: &str, label: &str, rows: Vec<El>) -> El {
    let mut card = col()
        .key(part(key, "list"))
        .role("list")
        .label(label.to_owned())
        .w_full()
        .max_w(CARD_W)
        .fill(t.k.c.bg_base)
        .radius(RADIUS.lg)
        .border(t.hair, t.border_muted());
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(el().key(format!("{}-rule-{i}", key)).h(t.hair).mx(ROW_PX).fill(t.border_muted()).a11y_hidden());
        }
        card = card.child(r);
    }
    card
}

/// One row of a card: a leading icon, a title over a wrapped description, and what trails.
pub(super) fn card_row(t: Theme, key: String, glyph: &'static Icon, title: &str, detail: &str, trailing: Option<El>) -> El {
    let copy = col()
        .key("copy")
        .grow(1.0)
        .w(0.0)
        .gap(COPY_GAP)
        .a11y_hidden()
        .child(t.typeset(TextRole::Strong, title.to_owned()).key("title"))
        .child(t.typeset(TextRole::Description, detail.to_owned()).key("detail").wrap());
    let r = row()
        .key(key)
        .role("listitem")
        .label(title.to_owned())
        .description(detail.to_owned())
        .min_h(t.metrics().row_h_described)
        .px(ROW_PX)
        .py(ROW_PY)
        .gap(ROW_GAP)
        .center_y()
        .child(icon(glyph, ICON).key("icon").color(t.k.c.icon_base).a11y_hidden())
        .child(copy);
    match trailing {
        Some(control) => r.child(control),
        None => r,
    }
}

/// One permission the step asks for.
pub struct PermissionRow {
    pub id: String,
    pub icon: &'static Icon,
    pub title: String,
    pub description: String,
    pub state: Permission,
}

impl PermissionRow {
    /// `PermissionRow::new("mic", &icons::WAVEFORM, "Microphone", "To hear you.", state)`: `id`
    /// names it to the callback and keys its row.
    pub fn new(id: impl Into<String>, icon: &'static Icon, title: impl Into<String>, description: impl Into<String>, state: Permission) -> Self {
        Self { id: id.into(), icon, title: title.into(), description: description.into(), state }
    }
}

/// Gives a row's control its press, from the app's callback and the row's id.
type Wire = Box<dyn Fn(&str, PermissionControl) -> PermissionControl>;

/// `PermissionStep::new("perms", title).lead(..).row(..).on_allow(..).build(t)`.
pub struct PermissionStep {
    key: String,
    title: String,
    lead: Option<String>,
    rows: Vec<PermissionRow>,
    allow: Option<Wire>,
}

impl PermissionStep {
    /// A step titled `title`: its heading, and the list's name.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), lead: None, rows: Vec::new(), allow: None }
    }

    /// The line under the title.
    pub fn lead(mut self, s: impl Into<String>) -> Self {
        self.lead = Some(s.into());
        self
    }

    /// The next row, unless one with its id is already in.
    pub fn row(mut self, row: PermissionRow) -> Self {
        if self.rows.iter().all(|r| r.id != row.id) {
            self.rows.push(row);
        }
        self
    }

    pub fn rows(self, rows: impl IntoIterator<Item = PermissionRow>) -> Self {
        rows.into_iter().fold(self, Self::row)
    }

    /// What pressing a row's control runs, given the row's `id`.
    pub fn on_allow<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.allow = Some(Box::new(move |id: &str, control: PermissionControl| {
            let (f, id) = (Rc::clone(&f), id.to_owned());
            control.on_press(move |s: &mut S, tx: &mut Tx| f(s, &id, tx))
        }));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let key = self.key;
        let mut heading = StepHeading::new(part(&key, "heading"), self.title.clone());
        if let Some(lead) = self.lead {
            heading = heading.lead(lead);
        }
        let rows = self
            .rows
            .into_iter()
            .map(|r| {
                let row_key = format!("{key}-row-{}", r.id);
                let mut control = PermissionControl::new(part(&row_key, "control"), r.state);
                if let Some(wire) = &self.allow {
                    control = wire(&r.id, control);
                }
                card_row(t, row_key, r.icon, &r.title, &r.description, Some(control.build(t)))
            })
            .collect();
        col().key(key.clone()).items_center().gap(STEP_GAP).child(heading.build(t)).child(card(t, &key, &self.title, rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use sleipnir_ui::icons;

    fn step(t: Theme<'static>) -> El {
        PermissionStep::new("perms", "Allow what Sleipnir needs")
            .lead("You can change these later.")
            .row(PermissionRow::new("mic", &icons::WAVEFORM, "Microphone", "To hear you when you talk.", Permission::Allow))
            .row(PermissionRow::new("keys", &icons::KEYBOARD, "Accessibility", "To type for you.", Permission::Waiting))
            .row(PermissionRow::new("bell", &icons::NOTIFICATIONS, "Notifications", "To tell you when it is done.", Permission::Allowed))
            .on_allow(|s: &mut Mounted, id: &str, _: &mut Tx| s.log.push(if id == "mic" { "mic" } else { "other" }))
            .build(t)
    }

    #[test]
    fn blocks_permission_step_is_a_list_of_rows_named_by_their_titles() {
        for t in both() {
            let rt = mount(t, step);
            let list = info(&rt, "perms-list");
            assert_eq!((list.role, list.label.as_deref()), ("list", Some("Allow what Sleipnir needs")));
            for (id, title, detail) in [
                ("mic", "Microphone", "To hear you when you talk."),
                ("keys", "Accessibility", "To type for you."),
                ("bell", "Notifications", "To tell you when it is done."),
            ] {
                let row = info(&rt, &format!("perms-row-{id}"));
                assert_eq!((row.role, row.label.as_deref()), ("listitem", Some(title)), "{id}");
                let node = a11y(&rt, &format!("perms-row-{id}")).map(|n| n.to_string()).unwrap_or_default();
                assert!(node.contains(detail), "described by {detail}: {node}");
                assert!(a11y(&rt, "title").is_none() && a11y(&rt, "icon").is_none(), "texts and icons are hidden");
            }
            assert_eq!(info(&rt, "perms-heading-title").role, "heading");
        }
    }

    #[test]
    fn blocks_permission_step_each_row_ends_in_the_librarys_control_in_its_state() {
        for t in both() {
            let rt = mount(t, step);
            for (id, role, name) in [("mic", "button", "Allow"), ("keys", "status", "Waiting…"), ("bell", "status", "Allowed")] {
                let c = info(&rt, &format!("perms-row-{id}-control"));
                assert_eq!((c.role, c.label.as_deref()), (role, Some(name)), "{id}");
                let row = info(&rt, &format!("perms-row-{id}"));
                assert!(c.rect[0] + c.rect[2] <= row.rect[0] + row.rect[2], "inside its row");
                assert!(inside(&rt, &format!("perms-row-{id}"), "icon").rect[2] > 0.0);
            }
        }
    }

    #[test]
    fn blocks_permission_step_allow_calls_back_with_the_rows_id_and_only_where_pressable() {
        let mut rt = mount(both()[0], step);
        click(&mut rt, "perms-row-keys-control");
        click(&mut rt, "perms-row-bell-control");
        assert!(rt.state.log.is_empty(), "Waiting and Allowed are not pressable");
        click(&mut rt, "perms-row-mic-control");
        assert_eq!(rt.state.log, ["mic"]);
    }

    #[test]
    fn blocks_permission_step_the_retry_states_call_back_too() {
        fn retry(t: Theme<'static>) -> El {
            PermissionStep::new("perms", "Allow")
                .row(PermissionRow::new("stale", &icons::WAVEFORM, "Microphone", "Still off.", Permission::Stale))
                .row(PermissionRow::new("restart", &icons::KEYBOARD, "Accessibility", "Restart to use it.", Permission::Restart))
                .on_allow(|s: &mut Mounted, id: &str, _: &mut Tx| s.log.push(if id == "stale" { "stale" } else { "restart" }))
                .build(t)
        }
        let mut rt = mount(both()[0], retry);
        click(&mut rt, "perms-row-stale-control");
        click(&mut rt, "perms-row-restart-control");
        assert_eq!(rt.state.log, ["stale", "restart"]);
    }

    #[test]
    fn blocks_permission_step_any_row_id_keeps_clear_of_the_cards_keys() {
        fn clash(t: Theme<'static>) -> El {
            PermissionStep::new("perms", "Allow")
                .row(PermissionRow::new("list", &icons::WAVEFORM, "A", "a", Permission::Allow))
                .row(PermissionRow::new("rule-1", &icons::WAVEFORM, "B", "b", Permission::Allow))
                .row(PermissionRow::new("heading", &icons::WAVEFORM, "C", "c", Permission::Allow))
                .build(t)
        }
        let rt = mount(both()[0], clash);
        for key in ["perms-list", "perms-rule-1", "perms-heading", "perms-row-list", "perms-row-rule-1", "perms-row-heading"] {
            assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some(key)).count(), 1, "{key} once");
        }
        assert_eq!(info(&rt, "perms-list").role, "list");
    }

    #[test]
    fn blocks_permission_step_a_repeated_row_id_keeps_its_first_row() {
        fn twice(t: Theme<'static>) -> El {
            PermissionStep::new("perms", "Allow")
                .row(PermissionRow::new("mic", &icons::WAVEFORM, "First", "a", Permission::Allow))
                .rows([PermissionRow::new("mic", &icons::WAVEFORM, "Second", "b", Permission::Allowed)])
                .build(t)
        }
        let rt = mount(both()[0], twice);
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("perms-row-mic")).count(), 1);
        assert_eq!(info(&rt, "perms-row-mic").label.as_deref(), Some("First"));
    }

    #[test]
    fn blocks_permission_step_card_sits_on_our_tokens_with_hairlines_between_rows() {
        for t in both() {
            let rt = mount(t, step);
            let list = info(&rt, "perms-list");
            assert_eq!((list.fill, list.radius), (t.k.c.bg_base, RADIUS.lg));
            assert!(list.rect[2] <= CARD_W);
            for i in [1, 2] {
                let rule = info(&rt, &format!("perms-rule-{i}"));
                assert_eq!((rule.rect[3], rule.fill), (t.hair, t.border_muted()), "{i}");
            }
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("perms-rule-0")), "none above the first row");
        }
    }
}
