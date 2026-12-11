//! Tabs: a tablist over the panel of its selected tab.
//!
//! `Tabs::new("lab").tab("overview", "Overview").tab("activity", "Activity").selected("overview")
//! .panel(body).on_select(|s: &mut App, id: &str, _| s.tab = id.to_owned()).build(t)` is a row of
//! tabs over the panel of the one selected. Which tab is selected is the app's: pass
//! `.selected(id)` and store the id [`on_select`](Tabs::on_select) is handed (an `&str`; copy it
//! if you keep it).
//!
//! - **Looks** ([`TabsLook`]): *underline* (the default) inks the selected tab in the text ink
//!   with an [`INDICATOR_H`] bar under it, the others muted, over a hairline under the whole
//!   list; *segmented* sits the tabs in a recessed track with the selected one raised, as the
//!   forms' segmented control does.
//! - **Reading**: the list is a `tablist` (named "Tabs", `.label(..)` renames it) and a single
//!   Tab stop, on the selected tab; each tab is a `tab` named by its label (its count is its
//!   description) and the selected one reads as selected. The panel is a `tabpanel` named by
//!   the selected tab's label, which that tab controls.
//! - **Keys** (automatic activation): Left and Right move to the next and previous tab, mirrored
//!   under RTL, and wrap; Home and End go to the first and last. Each also *selects* the tab it
//!   lands on and focuses it. Space and Return on a focused tab select it too.
//! - **Pointer**: a press selects as the button goes down, at once (`tx.instant()`); hover is
//!   instant. Pressing the selected tab asks for nothing.
//! - **Nothing moves**: every tab is drawn in the same weight whether selected or not, so a
//!   change of selection changes inks and the indicator, never a tab's width or place. A count
//!   is tabular: it moves only when it gains a digit.
//!
//! Parts are keyed `<key>-list`, `-tab-<id>`, `-panel`, and in the underline look `-rule` (the
//! hairline) and `-indicator` (inside the selected tab); inside a tab, `icon`, `label`, `count`.

use std::rc::Rc;

use rune::{Cursor, El, Icon, Key, KeyEvent, Orientation, Shadow, Tx, col, el, icon, row, text};
use rune_kit::SegmentedMetrics;

use crate::focus::FocusExt;
use crate::foundations::{RADIUS, SPACE, TextRole, Theme, motion, radius};

/// The underline's weight under the selected tab.
pub const INDICATOR_H: f32 = 2.0;
/// An underline tab's height.
const TAB_H: f32 = SPACE.xxl;
/// An underline tab's room either side of its words.
const TAB_PX: f32 = SPACE.md;
/// Between underline tabs.
const TAB_GAP: f32 = SPACE.xs;
/// Between a tab's icon, label and count.
const PART_GAP: f32 = SPACE.sm;
/// A tab's icon.
const ICON: f32 = 16.0;
/// Between the list and its panel.
const PANEL_GAP: f32 = SPACE.md;
/// The half-point ring the kit draws around a track and its raised segment.
const RING: f32 = 0.5;

/// How the tabs look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabsLook {
    /// Ink and a bar under the selected tab, over a hairline.
    #[default]
    Underline,
    /// A recessed track with the selected tab raised.
    Segmented,
}

/// One tab: `TabSpec::new("activity", "Activity").count(3).icon(&icons::CLOCK)`.
#[derive(Clone)]
pub struct TabSpec {
    id: String,
    label: String,
    icon: Option<&'static Icon>,
    count: Option<usize>,
}

impl TabSpec {
    /// A tab known by `id` (a stable name, used in its key) showing `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), icon: None, count: None }
    }

    /// A 16 pt icon before the label.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A count after the label: what is behind the tab.
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }
}

/// How the app hears of a choice, made once `on_select` is given: the state type is closed over
/// here, so `Tabs` itself needn't carry it.
struct Wire {
    /// Makes `tab` select `id` as the pointer goes down.
    press: Box<dyn Fn(El, &str) -> El>,
    /// Makes the list move and select by key.
    keys: Box<dyn Fn(El, Keys) -> El>,
}

/// What the list's key handler needs to know of the tabs.
struct Keys {
    ids: Vec<String>,
    /// The keys of the tabs, to focus the one the key lands on.
    tab_keys: Vec<String>,
    /// The selected tab's place.
    at: Option<usize>,
}

/// The tab a key moves to from the one at `from` among `count`: Left and Right step (mirrored
/// when `rtl`) and wrap, Home and End go to the ends; `None` for any other key. With no tab
/// selected, the forward step lands on the first and the backward one on the last.
pub fn step(key: &Key, from: Option<usize>, count: usize, rtl: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        Key::Home => Some(0),
        Key::End => Some(last),
        Key::Left | Key::Right => {
            let forward = matches!(key, Key::Right) != rtl;
            Some(match (from.map(|i| i.min(last)), forward) {
                (None, true) => 0,
                (None, false) => last,
                (Some(i), true) => (i + 1) % count,
                (Some(i), false) => (i + last) % count,
            })
        }
        _ => None,
    }
}

fn rtl() -> bool {
    sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `Tabs::new("lab").tab(..).selected(..).panel(..).on_select(..).build(t)`.
pub struct Tabs {
    key: String,
    tabs: Vec<TabSpec>,
    selected: Option<String>,
    look: TabsLook,
    panel: Option<El>,
    label: Option<String>,
    wire: Option<Wire>,
}

impl Tabs {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), tabs: Vec::new(), selected: None, look: TabsLook::default(), panel: None, label: None, wire: None }
    }

    /// The next tab: `id` names it in keys and in what `on_select` is handed.
    pub fn tab(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.tabs.push(TabSpec::new(id, label));
        self
    }

    /// The next tab, with an icon or a count.
    pub fn item(mut self, tab: TabSpec) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Several tabs, in order.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = TabSpec>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// The selected tab, by id: the app's state. None is selected unless set (or if no tab has
    /// the id), and then there is no panel.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    pub fn look(mut self, look: TabsLook) -> Self {
        self.look = look;
        self
    }

    /// What the selected tab shows. The app builds the panel of the selected tab only.
    pub fn panel(mut self, panel: El) -> Self {
        self.panel = Some(panel);
        self
    }

    /// The tablist's accessible name; "Tabs" by default. A blank one keeps the default.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.label = (!label.trim().is_empty()).then_some(label);
        self
    }

    /// A tab chosen, by press or key: `f` is handed the tab's id, to store as `.selected(..)`.
    /// It is called for a tab other than the selected one.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f: Rc<dyn Fn(&mut S, &str, &mut Tx)> = Rc::new(f);
        let on_press = Rc::clone(&f);
        self.wire = Some(Wire {
            press: Box::new(move |tab: El, id: &str| {
                let (f, id) = (Rc::clone(&on_press), id.to_owned());
                tab.press_on_down().on_press(move |s: &mut S, tx: &mut Tx| {
                    tx.instant();
                    f(s, &id, tx);
                })
            }),
            keys: Box::new(move |list: El, k: Keys| {
                let f = Rc::clone(&f);
                list.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
                        return false;
                    }
                    let Some(to) = step(&ev.key, k.at, k.ids.len(), rtl()) else { return false };
                    tx.instant();
                    if Some(to) != k.at {
                        f(s, &k.ids[to], tx);
                    }
                    tx.focus(k.tab_keys[to].clone(), true);
                    true
                })
            }),
        });
        self
    }

    pub fn build(self, t: Theme) -> El {
        let Tabs { key, tabs, selected, look, panel, label, wire } = self;
        let at = selected.as_deref().and_then(|id| tabs.iter().position(|s| s.id == id));
        let panel_key = part(&key, "panel");
        let has_panel = panel.is_some() && at.is_some();
        let n = tabs.len();

        let tab_keys: Vec<String> = tabs.iter().map(|s| part(&key, &format!("tab-{}", s.id))).collect();
        let ids: Vec<String> = tabs.iter().map(|s| s.id.clone()).collect();
        let panel_name = at.map(|i| tabs[i].label.clone());
        let mut built = Vec::with_capacity(n);
        for (i, spec) in tabs.iter().enumerate() {
            let on = at == Some(i);
            let mut e = tab(t, look, tab_keys[i].clone(), part(&key, "indicator"), spec, on, (i, n));
            if on && has_panel {
                e = e.controls(panel_key.clone());
            }
            if let (false, Some(wire)) = (on, &wire) {
                e = (wire.press)(e, &spec.id);
            }
            built.push(e);
        }

        let name = label.unwrap_or_else(|| sleipnir_i18n::t!("navigation.tabs").to_owned());
        let list_key = part(&key, "list");
        let mut list = match look {
            TabsLook::Underline => underline_list(t, &key, list_key),
            TabsLook::Segmented => segmented_list(t, list_key),
        };
        list = list.role("tablist").orientation(Orientation::Horizontal).label(name).focus_group().children(built);
        if let Some(wire) = &wire {
            list = (wire.keys)(list, Keys { ids, tab_keys, at });
        }

        let mut root = col().key(key).gap(PANEL_GAP);
        if look == TabsLook::Segmented {
            root = root.items_start();
        }
        root = root.child(list);
        if let (Some(panel), Some(name), true) = (panel, panel_name, has_panel) {
            root = root.child(col().key(panel_key).role("tabpanel").label(name).w_full().child(panel));
        }
        root
    }
}

/// The kit's segmented box: its theme's, else the built-in.
fn track(t: Theme) -> SegmentedMetrics {
    t.k.metrics.segmented.unwrap_or_else(|| SegmentedMetrics::kit(t.k))
}

/// The underline list: the tabs in a row, a hairline pinned along its foot under them.
fn underline_list(t: Theme, key: &str, list_key: String) -> El {
    let rule = el().key(part(key, "rule")).pin(Some(0.0), None, Some(0.0), Some(0.0)).h(t.hair).fill(t.border_muted()).a11y_hidden();
    row().key(list_key).w_full().h(TAB_H).gap(TAB_GAP).child(rule)
}

/// The segmented list: a recessed track the tabs sit in.
fn segmented_list(t: Theme, list_key: String) -> El {
    let (c, m) = (&t.k.c, track(t));
    row().key(list_key).h(m.height).center_y().padding(m.inset).gap(m.gap).radius(m.radius).fill(c.layer_01).box_shadow(Shadow {
        spread: RING,
        color: c.border_base,
        ..Default::default()
    })
}

/// One tab. `place` is its place among the tabs and how many there are, `indicator` the key the
/// underline takes if this is the selected tab.
fn tab(t: Theme, look: TabsLook, key: String, indicator: String, spec: &TabSpec, on: bool, place: (usize, usize)) -> El {
    let c = &t.k.c;
    // The same weight selected or not, so the tab's width never changes with the selection.
    let ink = if on { t.text() } else { t.muted() };
    let mut e = row()
        .key(key)
        .role("tab")
        .label(spec.label.clone())
        .focusable(true)
        .focus_selected(on)
        .position_in_set(place.0 + 1, place.1)
        .center()
        .gap(PART_GAP)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .focus_inset(t.p);
    e = match look {
        TabsLook::Underline => e.h(TAB_H).px(TAB_PX).radius(RADIUS.sm),
        TabsLook::Segmented => {
            let m = track(t);
            let (h, r) = (m.height - 2.0 * m.inset, radius::inner(m.radius, m.inset));
            let e = e.h(h).px(m.padding_x).radius(r);
            if on { e.fill(c.bg_base).box_shadow(Shadow { spread: RING, color: c.border_strong, ..Default::default() }) } else { e.hover(c.hover) }
        }
    };
    if let Some(glyph) = spec.icon {
        let mut g = icon(glyph, ICON).key("icon").color(ink).a11y_hidden();
        if !on {
            g = g.group_color(t.text());
        }
        e = e.child(g);
    }
    let mut words = t.typeset(TextRole::Row, spec.label.clone()).key("label").color(ink).truncate().a11y_hidden();
    if !on {
        words = words.group_color(t.text());
    }
    e = e.child(words);
    if let Some(n) = spec.count {
        e = e
            .description(n.to_string())
            .child(text(n.to_string()).key("count").font(t.tabular(t.font(TextRole::Meta))).color(t.faint()).a11y_hidden());
    }
    if on && look == TabsLook::Underline {
        e = e.child(el().key(indicator).pin(Some(0.0), None, Some(0.0), Some(0.0)).h(INDICATOR_H).fill(t.text()).a11y_hidden());
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside, states};
    use crate::icons;
    use rune::{Cx, Env, Mods, Runtime};

    /// A window of one view over the state the tabs report to.
    struct Demo {
        t: Theme<'static>,
        selected: String,
        log: Vec<String>,
        make: fn(&Demo) -> El,
    }

    fn demo(t: Theme<'static>, make: fn(&Demo) -> El) -> Runtime<Demo> {
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            col().key("frame").items_start().child((s.make)(s))
        }
        let mut rt = Runtime::new(Demo { t, selected: "overview".into(), log: Vec::new(), make }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn select(s: &mut Demo, id: &str, _: &mut Tx) {
        s.selected = id.to_owned();
        s.log.push(id.to_owned());
    }

    fn lab(s: &Demo, look: TabsLook) -> Tabs {
        Tabs::new("d")
            .item(TabSpec::new("overview", "Overview"))
            .item(TabSpec::new("activity", "Activity").count(3))
            .item(TabSpec::new("settings", "Settings").icon(&icons::CHEVRON_RIGHT))
            .selected(s.selected.clone())
            .look(look)
            .panel(el().key("body").size(200.0, 40.0))
            .on_select(select)
    }

    fn underline(s: &Demo) -> El {
        lab(s, TabsLook::Underline).build(s.t)
    }

    fn segmented(s: &Demo) -> El {
        lab(s, TabsLook::Segmented).build(s.t)
    }

    fn focus(rt: &mut Runtime<Demo>, key: &str) {
        let key = key.to_owned();
        rt.update(move |_, tx| tx.focus(key, true));
        rt.frame(0.0);
    }

    fn press(rt: &mut Runtime<Demo>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn focused(rt: &Runtime<Demo>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
    }

    fn down(rt: &mut Runtime<Demo>, key: &str) {
        let r = info(rt, key).rect;
        rt.pointer_down(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
    }

    /// The app selects `id` (as a press does, at once).
    fn choose(rt: &mut Runtime<Demo>, id: &'static str) {
        rt.update(move |s, tx| {
            s.selected = id.into();
            tx.instant();
        });
        rt.frame(0.0);
    }

    fn present(rt: &Runtime<Demo>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    const LOOKS: [fn(&Demo) -> El; 2] = [underline, segmented];

    #[test]
    fn navigation_tabs_step_moves_and_wraps_and_mirrors_under_rtl() {
        let (l, r, h, e) = (&Key::Left, &Key::Right, &Key::Home, &Key::End);
        assert_eq!([step(r, Some(0), 3, false), step(r, Some(2), 3, false)], [Some(1), Some(0)]);
        assert_eq!([step(l, Some(1), 3, false), step(l, Some(0), 3, false)], [Some(0), Some(2)]);
        assert_eq!([step(h, Some(2), 3, false), step(e, Some(0), 3, false)], [Some(0), Some(2)]);
        // Right to left, the arrows swap; Home and End stay the first and last.
        assert_eq!([step(r, Some(1), 3, true), step(l, Some(1), 3, true)], [Some(0), Some(2)]);
        assert_eq!([step(h, Some(1), 3, true), step(e, Some(1), 3, true)], [Some(0), Some(2)]);
        // Nothing selected: forward lands on the first, back on the last.
        assert_eq!([step(r, None, 3, false), step(l, None, 3, false)], [Some(0), Some(2)]);
        // Nothing to move among, or another key.
        assert_eq!([step(r, None, 0, false), step(h, None, 0, false)], [None, None]);
        assert_eq!(step(&Key::Up, Some(0), 3, false), None);
        assert_eq!(step(&Key::Tab, Some(0), 3, false), None);
        assert_eq!(step(r, Some(0), 1, false), Some(0));
    }

    #[test]
    fn navigation_tabs_read_as_a_tablist_of_named_tabs_with_one_selected() {
        for make in LOOKS {
            let rt = demo(both()[0], make);
            let list = info(&rt, "d-list");
            assert_eq!((list.role, list.label.as_deref()), ("tablist", Some("Tabs")));
            for (id, name) in [("overview", "Overview"), ("activity", "Activity"), ("settings", "Settings")] {
                let tab = info(&rt, &format!("d-tab-{id}"));
                assert_eq!((tab.role, tab.label.as_deref(), tab.focusable), ("tab", Some(name), true), "{id}");
                assert_eq!(tab.item_selected, id == "overview", "{id}");
                let node = a11y(&rt, &format!("d-tab-{id}")).unwrap_or_default();
                assert_eq!(node.to_string().matches(name).count(), 1, "named once: {node}");
                assert_eq!(states(&rt, &format!("d-tab-{id}")).contains("\"selected\""), id == "overview", "{id}: {node}");
            }
            let activity = a11y(&rt, "d-tab-activity").unwrap_or_default();
            assert_eq!(activity["description"], "3", "{activity}");
        }
    }

    #[test]
    fn navigation_tabs_list_is_one_tab_stop_on_the_selected_tab() {
        fn view(s: &Demo) -> El {
            col()
                .items_start()
                .child(el().key("before").size(40.0, 20.0).role("button").label("Before").focusable(true))
                .child(underline(s))
                .child(el().key("after").size(40.0, 20.0).role("button").label("After").focusable(true))
        }
        let mut rt = demo(both()[0], view);
        rt.update(|s, _| s.selected = "activity".into());
        rt.frame(0.0);
        focus(&mut rt, "before");
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("d-tab-activity"), "Tab lands on the selected tab");
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("after"), "and leaves the list at once");
    }

    #[test]
    fn navigation_tabs_the_panel_is_named_by_the_selected_tab() {
        for make in LOOKS {
            let mut rt = demo(both()[0], make);
            let panel = info(&rt, "d-panel");
            assert_eq!((panel.role, panel.label.as_deref()), ("tabpanel", Some("Overview")));
            assert!(present(&rt, "body") && info(&rt, "d-panel").rect[1] > info(&rt, "d-list").rect[1]);
            let node = a11y(&rt, "d-tab-overview").unwrap_or_default();
            assert!(node.to_string().contains("d-panel"), "the selected tab controls its panel: {node}");
            rt.update(|s, _| s.selected = "settings".into());
            rt.frame(0.0);
            assert_eq!(info(&rt, "d-panel").label.as_deref(), Some("Settings"), "the panel follows the selection");
        }
    }

    #[test]
    fn navigation_tabs_without_a_selected_tab_or_a_panel_have_no_panel() {
        let rt = demo(both()[0], |s| lab(s, TabsLook::Underline).selected("nope").build(s.t));
        assert!(!present(&rt, "d-panel") && !present(&rt, "body"), "no tab is selected");
        assert!(rt.elements().iter().all(|e| !e.item_selected || e.key.as_deref().is_none_or(|k| !k.starts_with("d-tab-"))));
        let rt = demo(both()[0], |s| Tabs::new("d").tab("overview", "Overview").selected(s.selected.clone()).build(s.t));
        assert!(!present(&rt, "d-panel"), "no panel was given");
        assert!(info(&rt, "d-tab-overview").item_selected);
    }

    #[test]
    fn navigation_tabs_arrows_home_and_end_move_and_select() {
        for make in LOOKS {
            let mut rt = demo(both()[0], make);
            focus(&mut rt, "d-tab-overview");
            press(&mut rt, Key::Right);
            assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("activity", Some("d-tab-activity")));
            assert!(info(&rt, "d-tab-activity").item_selected && !info(&rt, "d-tab-overview").item_selected);
            press(&mut rt, Key::End);
            assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("settings", Some("d-tab-settings")));
            press(&mut rt, Key::Right);
            assert_eq!(rt.state.selected, "overview", "Right from the last wraps");
            press(&mut rt, Key::Left);
            assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("settings", Some("d-tab-settings")), "Left from the first wraps");
            press(&mut rt, Key::Home);
            assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("overview", Some("d-tab-overview")));
            assert_eq!(rt.state.log, ["activity", "settings", "overview", "settings", "overview"]);
            press(&mut rt, Key::Home);
            assert_eq!(rt.state.log.len(), 5, "already there: nothing asked");
            assert_eq!(info(&rt, "d-panel").label.as_deref(), Some("Overview"));
        }
    }

    #[test]
    fn navigation_tabs_keys_with_a_modifier_or_other_keys_pass_by() {
        let mut rt = demo(both()[0], underline);
        focus(&mut rt, "d-tab-overview");
        rt.key(KeyEvent { key: Key::Right, mods: Mods { cmd: true, ..Mods::default() } });
        rt.frame(0.0);
        assert!(rt.state.log.is_empty());
        press(&mut rt, Key::Text("x".into()));
        assert!(rt.state.log.is_empty());
    }

    #[test]
    fn navigation_tabs_a_press_selects_as_the_button_goes_down() {
        for make in LOOKS {
            let mut rt = demo(both()[0], make);
            down(&mut rt, "d-tab-settings");
            assert_eq!(rt.state.log, ["settings"], "before the release");
            assert!(info(&rt, "d-tab-settings").item_selected);
            let r = info(&rt, "d-tab-settings").rect;
            rt.pointer_up(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            assert_eq!(rt.state.log, ["settings"], "the release asks nothing more");
            down(&mut rt, "d-tab-settings");
            assert_eq!(rt.state.log, ["settings"], "the selected tab asks for nothing");
        }
    }

    #[test]
    fn navigation_tabs_space_on_a_focused_tab_selects_it() {
        let mut rt = demo(both()[0], underline);
        focus(&mut rt, "d-tab-activity");
        rt.key(KeyEvent { key: Key::Text(" ".into()), mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["activity"]);
    }

    #[test]
    fn navigation_tabs_tabs_keep_their_size_and_place_as_the_selection_changes() {
        for make in LOOKS {
            for t in both() {
                let mut rt = demo(t, make);
                let ids = ["overview", "activity", "settings"];
                let before: Vec<[f32; 4]> = ids.iter().map(|id| info(&rt, &format!("d-tab-{id}")).rect).collect();
                let list = info(&rt, "d-list").rect;
                for id in ids {
                    choose(&mut rt, id);
                    let after: Vec<[f32; 4]> = ids.iter().map(|id| info(&rt, &format!("d-tab-{id}")).rect).collect();
                    assert_eq!(before, after, "selecting {id}");
                    assert_eq!(info(&rt, "d-list").rect, list, "selecting {id}");
                }
            }
        }
    }

    #[test]
    fn navigation_tabs_underline_inks_the_selected_tab_and_bars_it_in_both_themes() {
        for t in both() {
            let mut rt = demo(t, underline);
            for id in ["overview", "activity", "settings"] {
                choose(&mut rt, id);
                for other in ["overview", "activity", "settings"] {
                    let key = format!("d-tab-{other}");
                    let ink = inside(&rt, &key, "label").text_color;
                    assert_eq!(ink, Some(if other == id { t.text() } else { t.muted() }), "{other} while {id} is selected");
                    assert_eq!(
                        rt.elements().iter().any(|e| e.key.as_deref() == Some("d-indicator")
                            && e.path.starts_with(&info(&rt, &key).path)
                            && e.path != info(&rt, &key).path),
                        other == id
                    );
                }
                let (tab, bar) = (info(&rt, &format!("d-tab-{id}")), inside(&rt, &format!("d-tab-{id}"), "d-indicator"));
                assert_eq!((bar.rect[3], bar.fill), (INDICATOR_H, t.text()), "{id}'s bar");
                assert_eq!((bar.rect[0], bar.rect[2]), (tab.rect[0], tab.rect[2]), "as wide as the tab");
                assert_eq!(bar.rect[1] + bar.rect[3], tab.rect[1] + tab.rect[3], "along its foot");
                assert!(a11y(&rt, "d-indicator").is_none(), "decoration");
            }
            let (list, rule) = (info(&rt, "d-list"), inside(&rt, "d-list", "d-rule"));
            assert_eq!((rule.rect[3], rule.fill), (t.hair, t.border_muted()));
            assert_eq!((rule.rect[0], rule.rect[2]), (list.rect[0], list.rect[2]), "under the whole list");
            assert_eq!(rule.rect[1] + rule.rect[3], list.rect[1] + list.rect[3]);
            assert_eq!(inside(&rt, "d-tab-activity", "count").text_color, Some(t.faint()));
            assert!(a11y(&rt, "d-rule").is_none());
        }
    }

    #[test]
    fn navigation_tabs_segmented_raises_the_selected_segment_in_a_recessed_track() {
        for t in both() {
            let mut rt = demo(t, segmented);
            let m = t.k.metrics.segmented.unwrap_or_else(|| SegmentedMetrics::kit(t.k));
            let list = info(&rt, "d-list");
            assert_eq!((list.fill, list.radius, list.rect[3]), (t.k.c.layer_01, m.radius, m.height));
            for id in ["overview", "settings"] {
                choose(&mut rt, id);
                for other in ["overview", "activity", "settings"] {
                    let seg = info(&rt, &format!("d-tab-{other}"));
                    assert_eq!(seg.fill == t.k.c.bg_base, other == id, "{other} while {id} is selected");
                    assert_eq!(seg.rect[3], m.height - 2.0 * m.inset);
                    assert_eq!(seg.radius, (m.radius - m.inset).max(0.0));
                    assert!(
                        seg.rect[0] >= list.rect[0] + m.inset - 0.01 && seg.rect[0] + seg.rect[2] <= list.rect[0] + list.rect[2] - m.inset + 0.01,
                        "inside the track"
                    );
                    assert_eq!(inside(&rt, &format!("d-tab-{other}"), "label").text_color, Some(if other == id { t.text() } else { t.muted() }));
                }
            }
            assert!(!present(&rt, "d-indicator") && !present(&rt, "d-rule"), "no underline in this look");
        }
    }

    #[test]
    fn navigation_tabs_hover_lights_a_tab_at_once() {
        let near = |a: Option<rune::Color>, b: rune::Color| {
            a.is_some_and(|a| (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() + (a.a - b.a).abs() < 1e-3)
        };
        for t in both() {
            let mut rt = demo(t, underline);
            let r = info(&rt, "d-tab-activity").rect;
            rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            assert!(near(inside(&rt, "d-tab-activity", "label").text_color, t.text()), "the ink lands in the first frame");
            assert_eq!(inside(&rt, "d-tab-settings", "label").text_color, Some(t.muted()), "only the hovered tab");
            let mut rt = demo(t, segmented);
            let r = info(&rt, "d-tab-activity").rect;
            rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            rt.frame(0.0);
            assert_eq!(info(&rt, "d-tab-activity").hover, 1.0, "the fill lands in the first frame");
            assert_eq!(info(&rt, "d-tab-settings").hover, 0.0);
        }
    }

    #[test]
    fn navigation_tabs_icons_and_counts_come_with_their_tab() {
        let rt = demo(both()[0], underline);
        assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("icon") && e.path.starts_with(&info(&rt, "d-tab-settings").path)));
        let count = inside(&rt, "d-tab-activity", "count");
        assert!(count.text_style.is_some_and(|s| s.size == 11.0), "a meta-sized count");
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("count") && e.path.starts_with(&info(&rt, "d-tab-overview").path)));
        let (a, b) = (info(&rt, "d-tab-overview"), info(&rt, "d-tab-activity"));
        assert!(a.rect[0] + a.rect[2] <= b.rect[0], "in order");
    }

    #[test]
    fn navigation_tabs_the_list_can_be_renamed_and_tabs_without_a_handler_still_draw() {
        let rt = demo(both()[0], |s| {
            Tabs::new("d").tab("overview", "Overview").tab("other", "Other").selected(s.selected.clone()).label("Lab sections").build(s.t)
        });
        assert_eq!(info(&rt, "d-list").label.as_deref(), Some("Lab sections"));
        assert!(info(&rt, "d-tab-other").focusable);
        let mut rt = rt;
        down(&mut rt, "d-tab-other");
        assert!(rt.state.log.is_empty());
    }

    #[test]
    fn navigation_tabs_tabs_helper_takes_an_iterator_of_specs() {
        let rt = demo(both()[0], |s| {
            Tabs::new("d").tabs(["a", "b", "c"].map(|id| TabSpec::new(id, id.to_uppercase()))).selected("b").panel(el().key("body")).build(s.t)
        });
        assert_eq!(info(&rt, "d-tab-c").label.as_deref(), Some("C"));
        assert_eq!(info(&rt, "d-panel").label.as_deref(), Some("B"));
        assert!(info(&rt, "d-tab-b").item_selected);
    }
}
