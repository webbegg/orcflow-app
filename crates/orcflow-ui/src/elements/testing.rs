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
