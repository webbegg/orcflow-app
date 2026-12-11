//! FilterBar: filter chips as one choice, each with a count (hex's labs filter chips).
//!
//! ```ignore
//! FilterBar::new("store").option("all", t!("blocks.features.all"), 12).option("writing", "Writing", 5)
//!     .selected(&s.filter).on_select(|s: &mut App, id: &str, _| s.filter = id.to_owned()).build(t)
//! ```
//!
//! The bar is a row of the library's [`Chip`]s that wraps when the window is narrow (hex's
//! "More…" overflow menu is not ported). Which chip is chosen is the app's: pass
//! [`selected`](FilterBar::selected) and store the id [`on_select`](FilterBar::on_select) is
//! handed (an `&str`; copy it if you keep it). The callback runs for a chip other than the chosen
//! one, as the pointer goes down (`tx.instant()`).
//!
//! - **Reading**: the row is a `radiogroup` named by `t!("blocks.features.filter")` ("Filter"),
//!   its chips `radio`s named by their labels, the chosen one `checked`. The chips' words and
//!   counts stay out of the accessibility tree. Without `on_select` the chips are plain groups
//!   that only show their labels.
//! - **Keys**: the bar is one Tab stop, on the chosen chip. Left and Right move to the previous
//!   and next chip (mirrored under RTL, wrapping) and *choose* it, as
//!   [`Tabs`](sleipnir_ui::navigation::tabs::Tabs) does; Up and Down do the same without the
//!   mirror, as a radio group's do; Home and End go to the first and last. Space and Return on a
//!   focused chip press it too.
//! - **Look** (the chip's, see [`Chip`]): a 26 pt capsule, a hairline edge, the label and, faint
//!   after it, the count; the chosen chip is raised on `layer_02` with a stronger edge, and the
//!   focus ring is the library's.
//!
//! Keys: `<key>` is the bar and `<key>-<id>` each chip; inside a chip, `label` and `count`.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, Tx, row};
use sleipnir_ui::elements::Chip;
use sleipnir_ui::foundations::{SPACE, Theme};
use sleipnir_ui::navigation::tabs::step;

/// Between chips, along the row and between wrapped rows.
const CHIP_GAP: f32 = SPACE.xs;

/// The chip a key moves to: [`step`]'s, and Up and Down as a radio group has them, the previous
/// and the next chip whichever way the line runs.
fn target(key: &Key, from: Option<usize>, count: usize, rtl: bool) -> Option<usize> {
    match key {
        Key::Up => step(&Key::Left, from, count, false),
        Key::Down => step(&Key::Right, from, count, false),
        _ => step(key, from, count, rtl),
    }
}

/// One option: the id it is known by, its label and how many things it filters to.
struct Opt {
    id: String,
    label: String,
    count: usize,
}

/// The app's choice handler, over its state type.
type Choose<S> = dyn Fn(&mut S, &str, &mut Tx);

/// Makes a chip (by id; `true` when it is the chosen one) choose itself on press.
type PressWire = dyn Fn(Chip, &str, bool) -> Chip;

/// What the bar's key handler needs to know of its chips.
struct Keys {
    ids: Vec<String>,
    /// The keys of the chips, to focus the one a key lands on.
    chip_keys: Vec<String>,
    /// The chosen chip's place.
    at: Option<usize>,
}

/// How the app hears of a choice, made once `on_select` is given: the state type is closed over
/// here, so `FilterBar` itself needn't carry it.
struct Wire {
    press: Box<PressWire>,
    /// Makes the row move and choose by key.
    keys: Box<dyn Fn(El, Keys) -> El>,
}

/// `FilterBar::new("store").option("all", "All", 12).selected("all").on_select(..).build(t)`.
pub struct FilterBar {
    key: String,
    options: Vec<Opt>,
    selected: Option<String>,
    wire: Option<Wire>,
}

impl FilterBar {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), options: Vec::new(), selected: None, wire: None }
    }

    /// The next chip: `id` names it in keys and in what `on_select` is handed; `count` is what
    /// it filters to, faint after the label. An id given twice keeps its first chip.
    pub fn option(mut self, id: impl Into<String>, label: impl Into<String>, count: usize) -> Self {
        let id = id.into();
        if self.options.iter().all(|o| o.id != id) {
            self.options.push(Opt { id, label: label.into(), count });
        }
        self
    }

    /// The chosen chip, by id: the app's state. None is chosen unless set (or if no chip has the
    /// id).
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// A chip chosen, by press or key: `f` is handed the chip's id, to store as
    /// [`selected`](Self::selected). It is not called for the chip already chosen.
    pub fn on_select<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f: Rc<Choose<S>> = Rc::new(f);
        let on_press = Rc::clone(&f);
        self.wire = Some(Wire {
            press: Box::new(move |chip: Chip, id: &str, chosen: bool| {
                let (f, id) = (Rc::clone(&on_press), id.to_owned());
                chip.on_press(move |s: &mut S, tx: &mut Tx| {
                    if !chosen {
                        tx.instant();
                        f(s, &id, tx);
                    }
                })
            }),
            keys: Box::new(move |list: El, k: Keys| {
                let f = Rc::clone(&f);
                list.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
                        return false;
                    }
                    let Some(to) = target(&ev.key, k.at, k.ids.len(), crate::rtl()) else { return false };
                    tx.instant();
                    if Some(to) != k.at {
                        f(s, &k.ids[to], tx);
                    }
                    tx.focus(k.chip_keys[to].clone(), true);
                    true
                })
            }),
        });
        self
    }

    pub fn build(self, t: Theme) -> El {
        let FilterBar { key, options, selected, wire } = self;
        let at = selected.as_deref().and_then(|id| options.iter().position(|o| o.id == id));
        let chip_keys: Vec<String> = options.iter().map(|o| format!("{key}-{}", o.id)).collect();
        let mut chips = Vec::with_capacity(options.len());
        for (i, o) in options.iter().enumerate() {
            let chosen = at == Some(i);
            let mut chip = Chip::new(o.label.clone()).count(o.count).selected(chosen);
            if let Some(w) = &wire {
                chip = (w.press)(chip, &o.id, chosen);
            }
            let mut chip = chip.build(t).key(chip_keys[i].clone()).focus_selected(chosen);
            if wire.is_some() {
                // The chip presses on Space; Return is opt-in.
                chip = chip.press_on_return();
            }
            chips.push(chip);
        }
        let mut bar = row()
            .key(key)
            .role("radiogroup")
            .label(sleipnir_i18n::t!("blocks.features.filter"))
            .focus_group()
            .flex_wrap()
            .center_y()
            .gap(CHIP_GAP)
            .children(chips);
        if let Some(w) = &wire {
            bar = (w.keys)(bar, Keys { ids: options.into_iter().map(|o| o.id).collect(), chip_keys, at });
        }
        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, Mods, Runtime, col};
    use sleipnir_ui::elements::chip::CHIP_H;
    use sleipnir_ui::elements::testing::{a11y, both, click, info, inside, mount, states};

    /// A window of one bar over the state it reports to.
    struct Demo {
        t: Theme<'static>,
        selected: String,
        log: Vec<String>,
        wired: bool,
    }

    fn bar(s: &Demo) -> El {
        let bar = FilterBar::new("f").option("all", "All", 12).option("writing", "Writing", 5).option("meetings", "Meetings", 3);
        let bar = bar.selected(s.selected.clone());
        let bar = if s.wired {
            bar.on_select(|s: &mut Demo, id: &str, _: &mut Tx| {
                s.selected = id.to_owned();
                s.log.push(id.to_owned());
            })
        } else {
            bar
        };
        bar.build(s.t)
    }

    fn demo(t: Theme<'static>, wired: bool) -> Runtime<Demo> {
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            col().key("frame").items_start().child(bar(s))
        }
        let state = Demo { t, selected: "all".into(), log: Vec::new(), wired };
        let mut rt = Runtime::new(state, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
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

    #[test]
    fn blocks_filter_bar_is_one_radio_group_named_filter_of_keyed_radios() {
        for t in both() {
            let rt = demo(t, true);
            let list = info(&rt, "f");
            assert_eq!((list.role, list.label.as_deref()), ("radiogroup", Some("Filter")));
            for (id, name, on) in [("all", "All", true), ("writing", "Writing", false), ("meetings", "Meetings", false)] {
                let key = format!("f-{id}");
                let chip = info(&rt, &key);
                assert_eq!((chip.role, chip.label.as_deref(), chip.focusable), ("radio", Some(name), true), "{id}");
                assert_eq!(chip.rect[3], CHIP_H);
                assert_eq!(chip.item_selected, on, "{id}");
                assert_eq!(states(&rt, &key), if on { r#"["checked"]"# } else { r#"["unchecked"]"# }, "{id}");
                let node = a11y(&rt, &key).unwrap_or_default();
                assert_eq!(node.to_string().matches(name).count(), 1, "named once: {node}");
            }
        }
    }

    #[test]
    fn blocks_filter_bar_chips_show_a_faint_count_and_the_chosen_one_is_raised() {
        for t in both() {
            let rt = demo(t, true);
            assert_eq!(inside(&rt, "f-all", "count").text.as_deref(), Some("12"));
            assert_eq!(inside(&rt, "f-writing", "count").text_color, Some(t.faint()));
            assert_eq!(info(&rt, "f-all").fill, t.k.c.layer_02);
            assert_ne!(info(&rt, "f-writing").fill, t.k.c.layer_02);
            assert_eq!(info(&rt, "f-all").border_color, Some(t.k.c.border_base));
        }
    }

    #[test]
    fn blocks_filter_bar_press_chooses_another_chip_and_not_the_chosen_one() {
        let mut rt = demo(both()[0], true);
        click(&mut rt, "f-all");
        assert!(rt.state.log.is_empty(), "the chosen chip asks for nothing");
        click(&mut rt, "f-meetings");
        assert_eq!(rt.state.log, ["meetings"]);
        assert!(states(&rt, "f-meetings").contains("\"checked\""), "{}", states(&rt, "f-meetings"));
        assert!(states(&rt, "f-all").contains("unchecked"), "{}", states(&rt, "f-all"));
    }

    #[test]
    fn blocks_filter_bar_return_and_space_on_a_focused_chip_choose_it() {
        let mut rt = demo(both()[0], true);
        for (id, key) in [("writing", Key::Enter), ("meetings", Key::Text(" ".into()))] {
            focus(&mut rt, &format!("f-{id}"));
            press(&mut rt, key);
            assert_eq!(rt.state.selected, id);
        }
        assert_eq!(rt.state.log, ["writing", "meetings"]);
    }

    /// Tabs from a button before the bar choosing `selected`, and returns where focus lands.
    fn tab_in(selected: &str) -> (Runtime<Demo>, Option<String>) {
        fn view(s: &Demo) -> El {
            col().items_start().child(rune::el().key("before").size(40.0, 20.0).role("button").label("Before").focusable(true)).child(bar(s))
        }
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            view(s)
        }
        let t = both()[0];
        let mut rt = Runtime::new(Demo { t, selected: selected.into(), log: Vec::new(), wired: true }, root, (480.0, 360.0), Env::new(false, 2.0));
        rt.frame(0.0);
        focus(&mut rt, "before");
        press(&mut rt, Key::Tab);
        let at = focused(&rt);
        (rt, at)
    }

    #[test]
    fn blocks_filter_bar_with_no_chip_chosen_tab_lands_on_the_first_and_arrows_choose() {
        let (mut rt, at) = tab_in("nothing");
        assert_eq!(at.as_deref(), Some("f-all"), "the bar stays reachable");
        assert!(["f-all", "f-writing", "f-meetings"].iter().all(|k| states(&rt, k).contains("unchecked")), "none reads chosen");
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.log, ["all"], "from nothing, the first arrow chooses the first chip");
    }

    #[test]
    fn blocks_filter_bar_a_repeated_id_and_no_options_build_safely() {
        fn twice(t: Theme<'static>) -> El {
            FilterBar::new("f").option("all", "All", 1).option("all", "All again", 2).selected("all").build(t)
        }
        fn none(t: Theme<'static>) -> El {
            FilterBar::new("f").selected("all").build(t)
        }
        let rt = mount(both()[0], twice);
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("f-all")).count(), 1, "the first option with an id wins");
        assert_eq!(inside(&rt, "f-all", "count").text.as_deref(), Some("1"));
        let rt = mount(both()[0], none);
        assert!(rt.elements().iter().all(|e| e.role != "radio"), "no options, no radios");
    }

    #[test]
    fn blocks_filter_bar_is_one_tab_stop_on_the_chosen_chip() {
        fn view(s: &Demo) -> El {
            col()
                .items_start()
                .child(rune::el().key("before").size(40.0, 20.0).role("button").label("Before").focusable(true))
                .child(bar(s))
                .child(rune::el().key("after").size(40.0, 20.0).role("button").label("After").focusable(true))
        }
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            view(s)
        }
        let t = both()[0];
        let mut rt = Runtime::new(Demo { t, selected: "writing".into(), log: Vec::new(), wired: true }, root, (480.0, 360.0), Env::new(false, 2.0));
        rt.frame(0.0);
        focus(&mut rt, "before");
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("f-writing"), "Tab lands on the chosen chip");
        press(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("after"), "and leaves the bar at once");
    }

    #[test]
    fn blocks_filter_bar_arrows_home_and_end_move_and_choose() {
        let mut rt = demo(both()[0], true);
        focus(&mut rt, "f-all");
        press(&mut rt, Key::Right);
        assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("writing", Some("f-writing")));
        assert!(info(&rt, "f-writing").item_selected && !info(&rt, "f-all").item_selected);
        press(&mut rt, Key::End);
        assert_eq!((rt.state.selected.as_str(), focused(&rt).as_deref()), ("meetings", Some("f-meetings")));
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.selected, "all", "Right wraps to the first");
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.selected, "meetings", "Left wraps to the last");
        press(&mut rt, Key::Home);
        assert_eq!(rt.state.selected, "all");
        assert_eq!(rt.state.log, ["writing", "meetings", "all", "meetings", "all"]);
        press(&mut rt, Key::Down);
        assert_eq!((rt.state.selected.as_str(), rt.state.log.len()), ("writing", 6), "Down goes on");
        press(&mut rt, Key::Up);
        assert_eq!((rt.state.selected.as_str(), rt.state.log.len()), ("all", 7), "Up goes back");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.log.len(), 7, "another key moves nothing");
    }

    #[test]
    fn blocks_filter_bar_under_rtl_the_arrows_swap() {
        // The mirror itself is `step`'s (tested with Tabs); the bar passes the window's direction.
        assert_eq!([target(&Key::Right, Some(1), 3, true), target(&Key::Left, Some(1), 3, true)], [Some(0), Some(2)]);
        // Up and Down do not mirror.
        assert_eq!([target(&Key::Down, Some(1), 3, true), target(&Key::Up, Some(1), 3, true)], [Some(2), Some(0)]);
        assert!(!crate::rtl(), "tests run left to right");
    }

    #[test]
    fn blocks_filter_bar_without_a_handler_only_shows_its_labels() {
        let mut rt = demo(both()[0], false);
        assert_eq!(info(&rt, "f-all").role, "group");
        assert!(!info(&rt, "f-writing").focusable);
        click(&mut rt, "f-writing");
        assert!(rt.state.log.is_empty());
    }

    #[test]
    fn blocks_filter_bar_wraps_instead_of_overflowing() {
        fn view(s: &Demo) -> El {
            bar(s).w(120.0)
        }
        fn root(s: &Demo, _: &mut Cx<Demo>) -> El {
            col().items_start().child(view(s))
        }
        let t = both()[0];
        let mut rt = Runtime::new(Demo { t, selected: "all".into(), log: Vec::new(), wired: true }, root, (480.0, 360.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (list, last) = (info(&rt, "f"), info(&rt, "f-meetings"));
        assert!(last.rect[1] > info(&rt, "f-all").rect[1], "the last chip wraps to a new line");
        assert!(last.rect[1] + last.rect[3] <= list.rect[1] + list.rect[3] + 0.5, "the bar grows to hold it");
    }
}
