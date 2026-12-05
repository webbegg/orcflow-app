//! Mounting elements in a headless window for their tests.

use rune::{Cx, El, ElementInfo, Env, Runtime, col};

use crate::foundations::Theme;
use crate::palette::pal;

/// What a test window holds: the theme and the view it draws in it.
pub type Mounted = (Theme<'static>, fn(Theme<'static>) -> El);

/// The light and the dark theme, at 2x.
pub fn both() -> [Theme<'static>; 2] {
    [Theme::new(pal(false), 2.0), Theme::new(pal(true), 2.0)]
}

/// A 480 × 360 window drawing what `view` builds in `t`, after one frame.
pub fn mount(t: Theme<'static>, view: fn(Theme<'static>) -> El) -> Runtime<Mounted> {
    fn root(s: &Mounted, _: &mut Cx<Mounted>) -> El {
        col().items_start().child((s.1)(s.0))
    }
    let mut rt = Runtime::new((t, view), root, (480.0, 360.0), Env::new(t.dark(), 2.0));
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
