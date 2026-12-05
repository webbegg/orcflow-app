//! Mounting elements in a headless window for their tests.

use rune::{Cx, El, ElementInfo, Env, Runtime, col};

use crate::foundations::Theme;
use crate::palette::pal;

/// What a test window holds: the theme, the view it draws in it, and what its handlers did.
pub struct Mounted {
    pub t: Theme<'static>,
    pub view: fn(Theme<'static>) -> El,
    /// Handlers over `Mounted` push here: `|s: &mut Mounted, _| s.log.push("saved")`.
    pub log: Vec<&'static str>,
}

/// The light and the dark theme, at 2x.
pub fn both() -> [Theme<'static>; 2] {
    [Theme::new(pal(false), 2.0), Theme::new(pal(true), 2.0)]
}

/// A 480 × 360 window drawing what `view` builds in `t`, after one frame.
pub fn mount(t: Theme<'static>, view: fn(Theme<'static>) -> El) -> Runtime<Mounted> {
    fn root(s: &Mounted, _: &mut Cx<Mounted>) -> El {
        col().items_start().child((s.view)(s.t))
    }
    let mut rt = Runtime::new(Mounted { t, view, log: Vec::new() }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

/// What a layered test window holds: as [`Mounted`], with a view that also pushes onto the
/// overlay layer, and a flag the view reads to show its overlay (`open`).
pub struct Layered {
    pub t: Theme<'static>,
    pub view: fn(&Layered, &mut Vec<El>) -> El,
    pub open: bool,
    pub log: Vec<&'static str>,
}

/// A 480 × 360 window drawing `view` as the shell draws a page: the page, then whatever it
/// pushed onto `layer` above it, filling the window. Starts `open`; after one frame.
pub fn mount_layered(t: Theme<'static>, view: fn(&Layered, &mut Vec<El>) -> El) -> Runtime<Layered> {
    fn root(s: &Layered, _: &mut Cx<Layered>) -> El {
        let mut layer = Vec::new();
        let page = (s.view)(s, &mut layer);
        rune::el().key("window").w_full().h_full().child(col().items_start().child(page)).children(layer)
    }
    let mut rt = Runtime::new(Layered { t, view, open: true, log: Vec::new() }, root, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

/// The element keyed `key`.
pub fn info<S>(rt: &Runtime<S>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
}

/// The element keyed `child` inside the one keyed `parent`.
pub fn inside<S>(rt: &Runtime<S>, parent: &str, child: &str) -> ElementInfo {
    let p = info(rt, parent);
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(child) && e.path.starts_with(&p.path) && e.path != p.path)
        .unwrap_or_else(|| panic!("no {child} inside {parent}"))
}

/// What assistive technology is told about the element keyed `key` (its `role`, `name`,
/// `states`, `url`…), or `None` when it is not in the accessibility tree.
pub fn a11y<S>(rt: &Runtime<S>, key: &str) -> Option<serde_json::Value> {
    fn find(v: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
        if v.get("key").and_then(|k| k.as_str()) == Some(key) {
            return Some(v.clone());
        }
        v.get("children")?.as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.accessibility_json(), key)
}

/// The states assistive technology reads for `key` (`checked`, `expanded`…), as JSON text.
pub fn states<S>(rt: &Runtime<S>, key: &str) -> String {
    a11y(rt, key).and_then(|n| n.get("states").map(|s| s.to_string())).unwrap_or_default()
}

/// A click in the middle of the element keyed `key`, then a frame.
pub fn click<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let r = info(rt, key).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn testing_a_layered_mount_draws_the_layer_over_the_page() {
    fn view(s: &Layered, layer: &mut Vec<El>) -> El {
        if s.open {
            layer.push(rune::el().key("over").absolute(0.0, 0.0).w_full().h_full());
        }
        rune::el().key("page").size(10.0, 10.0)
    }
    let mut rt = mount_layered(both()[0], view);
    assert!(rt.state.log.is_empty() && !rt.state.t.dark());
    assert_eq!(info(&rt, "over").rect, [0.0, 0.0, 480.0, 360.0], "the layer fills the window");
    assert!(info(&rt, "page").rect[2] > 0.0);
    rt.update(|s, _| s.open = false);
    rt.frame(0.0);
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("over") || e.exiting), "closing drops it");
}
