//! Dropzone: where files are dropped, or picked with a button (opencode's composer dropzone,
//! adapted to a form control: an area in a form instead of an overlay over a page).
//!
//! A hairline-bordered area (radius `lg`) with an icon, a title ("Drop files here"), a hint and a
//! "Choose…" button. It reads as a `group` named by its title. While a file is dragged over it
//! (`active`) it takes an accent wash and border.
//!
//! Rune takes file drops per element, so [`Dropzone::on_drop`] hands the dropped paths straight
//! to the app, and [`Dropzone::on_hover`] says when a drag enters or leaves it, so the app can
//! set `active`. (Rune only reports a hover to an element that also takes drops, so `on_hover`
//! works alongside `on_drop`.) Nothing here keeps state: `active` is passed in.
//!
//! ```ignore
//! Dropzone::new()
//!     .hint("PNG, JPG or PDF, up to 10 MB")
//!     .active(s.over)
//!     .on_hover(|s: &mut App, over, _| s.over = over)
//!     .on_drop(|s: &mut App, paths, _| s.attach(paths))
//!     .on_pick(|s: &mut App, _| s.open_file_dialog())
//!     .build(t)
//! ```

use std::path::PathBuf;

use rune::{El, Tx, col, icon};
use rune_kit::{Button, ButtonVariant};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use crate::icons;

/// What the title says unless the form names its own.
pub const TITLE: &str = "Drop files here";
/// What the button says unless the form names its own.
pub const PICK: &str = "Choose…";
/// The upload icon's side.
const ICON: f32 = 24.0;
/// Extra room above the button, so it stands apart from the words.
const PICK_GAP: f32 = SPACE.xs;
/// The area's padding on every side.
const PAD: f32 = SPACE.xl;

type Apply = Box<dyn FnOnce(El) -> El>;
type Press = Box<dyn FnOnce(Button) -> Button>;

/// `Dropzone::new().hint("PNG or JPG").active(over).on_drop(..).on_pick(..).build(t)`.
pub struct Dropzone {
    title: String,
    hint: Option<String>,
    pick: String,
    active: bool,
    on_pick: Option<Press>,
    hooks: Vec<Apply>,
}

impl Default for Dropzone {
    fn default() -> Self {
        Self::new()
    }
}

impl Dropzone {
    pub fn new() -> Self {
        Self { title: TITLE.to_owned(), hint: None, pick: PICK.to_owned(), active: false, on_pick: None, hooks: Vec::new() }
    }

    /// The headline, in place of "Drop files here": the area's accessible name too.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// A line of what it takes (kinds, size), under the title: the area's description too.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The button's words, in place of "Choose…".
    pub fn pick_label(mut self, label: impl Into<String>) -> Self {
        self.pick = label.into();
        self
    }

    /// A file is being dragged over the area: it takes the accent wash and border.
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// The "Choose…" button: open the app's file dialog.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_pick = Some(Box::new(move |b: Button| b.on_press_tx(f)));
        self
    }

    /// Files were dropped on the area, as paths.
    pub fn on_drop<S: 'static>(mut self, f: impl Fn(&mut S, Vec<PathBuf>, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |e: El| e.on_drop_files(move |s: &mut S, files: &[PathBuf], tx: &mut Tx| f(s, files.to_vec(), tx))));
        self
    }

    /// A file drag came over the area (`true`) or left it, or dropped (`false`): set what
    /// [`active`](Self::active) is given from it. Needs [`on_drop`](Self::on_drop) as well.
    pub fn on_hover<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |e: El| e.on_drop_hover(f)));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let accent = t.tone(Tone::Accent);
        let mut area = col()
            .role("group")
            .label(self.title.clone())
            .w_full()
            .padding(PAD)
            .gap(SPACE.sm)
            .items_center()
            .radius(RADIUS.lg)
            .border(t.hair, if self.active { accent.fg } else { t.border() })
            .fill(if self.active { accent.bg } else { c.bg_base })
            .child(icon(&icons::CLOUD_UPLOAD, ICON).key("icon").color(if self.active { c.icon_accent } else { c.icon_muted }).a11y_hidden())
            .child(t.typeset(TextRole::Label, self.title).key("title").color(t.text()).a11y_hidden());
        if let Some(hint) = self.hint {
            area = area
                .description(hint.clone())
                .child(t.typeset(TextRole::Description, hint).key("hint").max_w(t.metrics().copy_w).wrap().a11y_hidden());
        }
        let mut pick = Button::new(self.pick).variant(ButtonVariant::Neutral);
        if let Some(press) = self.on_pick {
            pick = press(pick);
        }
        area = area.child(pick.build(t.k).key("pick").mt(PICK_GAP));
        for hook in self.hooks {
            area = hook(area);
        }
        area
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Mounted, a11y, both, click, info, inside, mount};

    fn rest(t: Theme<'static>) -> El {
        Dropzone::new().hint("PNG, JPG or PDF").on_pick(|s: &mut Mounted, _: &mut Tx| s.log.push("pick")).build(t).key("zone")
    }

    fn over(t: Theme<'static>) -> El {
        Dropzone::new().hint("PNG, JPG or PDF").active(true).build(t).key("zone")
    }

    fn live(t: Theme<'static>) -> El {
        Dropzone::new()
            .on_drop(|s: &mut Mounted, files: Vec<PathBuf>, _: &mut Tx| s.log.push(if files.len() == 2 { "two files" } else { "other" }))
            .on_hover(|s: &mut Mounted, over, _: &mut Tx| s.log.push(if over { "over" } else { "left" }))
            .build(t)
            .key("zone")
    }

    #[test]
    fn forms_dropzone_is_a_group_named_by_its_title_with_the_hint_as_description() {
        for t in both() {
            let rt = mount(t, rest);
            let zone = info(&rt, "zone");
            assert_eq!((zone.role, zone.label.as_deref()), ("group", Some(TITLE)));
            assert_eq!(zone.radius, RADIUS.lg);
            let node = a11y(&rt, "zone").map(|n| n.to_string()).unwrap_or_default();
            assert!(node.contains("PNG, JPG or PDF"), "{node}");
            for part in ["icon", "title", "hint"] {
                assert!(a11y(&rt, part).is_none(), "{part} is not read on its own");
            }
            assert_eq!(inside(&rt, "zone", "title").text.as_deref(), Some(TITLE));
            let pick = inside(&rt, "zone", "pick");
            assert_eq!((pick.role, pick.label.as_deref()), ("button", Some(PICK)));
        }
    }

    #[test]
    fn forms_dropzone_active_takes_the_accent_wash_and_border() {
        for t in both() {
            let (at_rest, active) = (info(&mount(t, rest), "zone"), info(&mount(t, over), "zone"));
            let accent = t.tone(Tone::Accent);
            assert_eq!((active.fill, active.border_color), (accent.bg, Some(accent.fg)));
            assert_eq!((at_rest.fill, at_rest.border_color), (t.k.c.bg_base, Some(t.border())));
            assert_ne!(at_rest.fill, active.fill);
            assert_eq!(at_rest.rect, active.rect, "nothing moves while a file is over it");
        }
    }

    #[test]
    fn forms_dropzone_choose_button_calls_pick() {
        let mut rt = mount(both()[0], rest);
        click(&mut rt, "pick");
        assert_eq!(rt.state.log, ["pick"]);
    }

    #[test]
    fn forms_dropzone_hands_dropped_paths_to_the_app() {
        let mut rt = mount(both()[0], live);
        let r = info(&rt, "zone").rect;
        let at = Some((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0));
        rt.drag_files(vec!["a.png".into(), "b.png".into()], at);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["over"]);
        rt.drop_files(vec!["a.png".into(), "b.png".into()], at);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["over", "left", "two files"]);
    }

    #[test]
    fn forms_dropzone_names_its_own_words() {
        fn worded(t: Theme<'static>) -> El {
            Dropzone::new().title("Drop a model").pick_label("Browse…").build(t).key("zone")
        }
        let rt = mount(both()[1], worded);
        assert_eq!(info(&rt, "zone").label.as_deref(), Some("Drop a model"));
        assert_eq!(inside(&rt, "zone", "pick").label.as_deref(), Some("Browse…"));
        assert!(a11y(&rt, "hint").is_none(), "no hint, no line for it");
    }
}
