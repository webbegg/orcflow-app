//! SearchField and FilterField: a text field for narrowing a list.
//!
//! A [`SearchField`] is the kit's [`TextInput`] with a leading magnifier and a clear (×) button
//! once there is text (hex's labs search, opencode's `search_field`): a boxed field that sits
//! beside a title. A [`FilterField`] is opencode's `filter_field`, the quiet one at the head of a
//! sidebar: no fill at rest, the hover overlay under the pointer and a hairline focus border.
//!
//! Neither keeps the text: pass the app's [`TextEdit`] and say where it lives with `.on_edit`
//! (`|s: &mut App| &mut s.query`), so typing, the caret and the selection are the kit's own.
//! `.on_clear` runs when the × is pressed; clearing the text there is the app's.

use rune::{Color, El, Spring, TextEdit, Tx, el, icon, row};
use rune_kit::{Acts, TextInput};

use crate::focus::FocusExt;
use crate::foundations::radius::inner;
use crate::foundations::{RADIUS, SPACE, Theme, motion};
use crate::icons;

/// A search field's width unless `.width` says otherwise (hex's `SEARCH_WIDTH`).
pub const SEARCH_W: f32 = 220.0;
/// The magnifier of a search field, and of a filter field.
const SEARCH_ICON: f32 = 16.0;
const FILTER_ICON: f32 = 14.0;
/// The clear button's side, in both fields, and the cross inside it.
pub const CLEAR_SIDE: f32 = 20.0;
const CLEAR_ICON: f32 = 16.0;
/// A filter field's height, its end padding and the gap before its clear button.
pub const FILTER_H: f32 = 28.0;
const FILTER_PR: f32 = SPACE.xs;
const FILTER_GAP: f32 = SPACE.xs;
/// The filter's corners, and its clear button's: concentric with them, as far from the corner as
/// the button's end padding (`FILTER_H`'s own 4 pt either side of the 20 pt button).
const FILTER_RADIUS: f32 = RADIUS.md;
const FILTER_CLEAR_RADIUS: f32 = inner(FILTER_RADIUS, FILTER_PR);
/// The names assistive technology reads on the clear buttons.
pub const CLEAR_SEARCH: &str = "Clear search";
pub const CLEAR_FILTER: &str = "Clear filter";

const _: () = assert!((FILTER_H - CLEAR_SIDE) / 2.0 == FILTER_PR);
const _: () = assert!(FILTER_CLEAR_RADIUS == RADIUS.xs);

/// What a field does to its [`TextInput`] before it builds: `.on_edit` and the other hooks are
/// generic over the app's state, so they are kept as closures until then.
type Hook = Box<dyn FnOnce(TextInput) -> TextInput>;

/// The × button of a field, keyed `clear`: a muted cross on the hover overlay, a Tab stop.
fn clear_button(t: Theme, name: &str, radius: f32, acts: Acts) -> El {
    let c = &t.k.c;
    let button = el()
        .key("clear")
        .role("button")
        .label(name.to_owned())
        .size(CLEAR_SIDE, CLEAR_SIDE)
        .center()
        .radius(radius)
        .focusable(true)
        .focus_inset(t.p)
        .hover(c.hover)
        .press(c.pressed)
        .hover_motion(motion::INSTANT, motion::INSTANT)
        .child(icon(&icons::CLOSE, CLEAR_ICON).key("icon").color(c.icon_muted).a11y_hidden());
    acts.apply(button, true)
}

/// `SearchField::new(&s.query).placeholder("Search 12 labs").on_edit(|s: &mut App| &mut s.query)
/// .on_clear(|s: &mut App, _| s.query.clear()).build(t)`: a 220 pt boxed field, a magnifier
/// before the text and, once there is text, a × named "Clear search" after it.
pub struct SearchField {
    edit: TextEdit,
    placeholder: String,
    label: Option<String>,
    width: Option<f32>,
    hooks: Vec<Hook>,
    clear: Acts,
}

impl SearchField {
    pub fn new(edit: &TextEdit) -> Self {
        Self { edit: edit.clone(), placeholder: String::new(), label: None, width: Some(SEARCH_W), hooks: Vec::new(), clear: Acts::new() }
    }

    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = p.into();
        self
    }

    /// The field's accessible name; without it the placeholder names it.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// Width in points ([`SEARCH_W`] unless set); `None` fills the parent.
    pub fn width(mut self, w: Option<f32>) -> Self {
        self.width = w;
        self
    }

    /// Where the text lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_edit(f)));
        self
    }

    /// After each edit of the text.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_change(f)));
        self
    }

    /// Return pressed in the field.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_submit(f)));
        self
    }

    /// The × pressed: empty the text, and whatever the search shows follows.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.clear.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let mut input = TextInput::new(&self.edit).placeholder(self.placeholder).width(self.width).leading_icon(&icons::MAGNIFYING_GLASS);
        input = input.leading_icon_size(SEARCH_ICON);
        if let Some(label) = self.label {
            input = input.label(label);
        }
        for hook in self.hooks {
            input = hook(input);
        }
        if !self.edit.text.is_empty() {
            input = input.trailing(clear_button(t, CLEAR_SEARCH, RADIUS.sm, self.clear));
        }
        input.build(t.k)
    }
}

/// `FilterField::new(&s.filter).placeholder("Filter").on_edit(|s: &mut App| &mut s.filter)
/// .on_clear(|s: &mut App, _| s.filter.clear()).build(t)`: the sidebar's quiet filter, 28 pt,
/// with a magnifier and, once there is text, a 20 pt × named "Clear filter".
pub struct FilterField {
    edit: TextEdit,
    placeholder: String,
    label: Option<String>,
    width: Option<f32>,
    hooks: Vec<Hook>,
    clear: Acts,
}

impl FilterField {
    pub fn new(edit: &TextEdit) -> Self {
        Self { edit: edit.clone(), placeholder: String::new(), label: None, width: None, hooks: Vec::new(), clear: Acts::new() }
    }

    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = p.into();
        self
    }

    /// The field's accessible name; without it the placeholder names it.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    /// Width in points; it fills the parent unless set.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// Where the text lives in the app's state: typing, the caret and the selection edit it.
    pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_edit(f)));
        self
    }

    /// After each edit of the text.
    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_change(f)));
        self
    }

    /// Return pressed in the field.
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.hooks.push(Box::new(move |i| i.on_submit(f)));
        self
    }

    /// The × pressed: empty the text, and the list it filters follows.
    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.clear.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let focused = self.edit.focused;
        // The kit's plain field: no box of its own, so this frame is the look.
        let mut input = TextInput::new(&self.edit)
            .plain()
            .width(None)
            .placeholder(self.placeholder)
            .leading_icon(&icons::MAGNIFYING_GLASS)
            .leading_icon_size(FILTER_ICON);
        if let Some(label) = self.label {
            input = input.label(label);
        }
        for hook in self.hooks {
            input = hook(input);
        }
        let mut frame = row()
            .key("filter")
            .h(FILTER_H)
            .pr(FILTER_PR)
            .gap(FILTER_GAP)
            .center_y()
            .radius(FILTER_RADIUS)
            .fill(if focused { c.hover } else { Color::TRANSPARENT })
            .hover(c.hover)
            .hover_motion(motion::INSTANT, motion::INSTANT)
            .border(t.hair, if focused { c.border_focus } else { Color::TRANSPARENT })
            .motion(Spring::NONE)
            .child(input.build(t.k).grow(1.0).shrink().min_w(0.0));
        frame = match self.width {
            Some(w) => frame.w(w),
            None => frame.w_full(),
        };
        if !self.edit.text.is_empty() {
            frame = frame.child(clear_button(t, CLEAR_FILTER, FILTER_CLEAR_RADIUS, self.clear));
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, click, info, inside, mount};

    fn search_filled(t: Theme<'static>) -> El {
        row()
            .gap(SPACE.md)
            .child(SearchField::new(&TextEdit::new("rust")).placeholder("Search 12 labs").build(t).key("filled"))
            .child(SearchField::new(&TextEdit::new("")).placeholder("Search 12 labs").build(t).key("empty"))
            .child(SearchField::new(&TextEdit::new("")).placeholder("Search").width(Some(SEARCH_W + 40.0)).build(t).key("wide"))
    }

    fn search_clear(t: Theme<'static>) -> El {
        SearchField::new(&TextEdit::new("rust"))
            .placeholder("Search")
            .on_clear(|s: &mut crate::elements::testing::Mounted, _: &mut Tx| s.log.push("clear"))
            .build(t)
            .key("search")
    }

    #[test]
    fn forms_search_clear_shows_only_with_text_and_is_named() {
        for t in both() {
            let rt = mount(t, search_filled);
            let clear = inside(&rt, "filled", "clear");
            assert_eq!((clear.role, clear.label.as_deref()), ("button", Some(CLEAR_SEARCH)));
            assert!(clear.focusable);
            assert_eq!((clear.rect[2], clear.rect[3]), (CLEAR_SIDE, CLEAR_SIDE));
            assert!(a11y(&rt, "clear").is_some());
            let p = info(&rt, "empty").path;
            let found = rt.elements().into_iter().any(|e| e.key.as_deref() == Some("clear") && e.path.starts_with(&p) && e.path != p);
            assert!(!found, "an empty field has no clear button");
        }
    }

    #[test]
    fn forms_search_has_a_magnifier_and_the_named_width() {
        for t in both() {
            let rt = mount(t, search_filled);
            assert!(inside(&rt, "filled", "leading").rect[2] > 0.0);
            assert_eq!(info(&rt, "filled").rect[2], SEARCH_W);
            assert_eq!(info(&rt, "empty").rect[2], SEARCH_W);
            assert_eq!(info(&rt, "wide").rect[2], SEARCH_W + 40.0);
        }
    }

    #[test]
    fn forms_search_names_the_editor_by_placeholder_or_label() {
        fn view(t: Theme<'static>) -> El {
            row()
                .child(SearchField::new(&TextEdit::new("")).placeholder("Search labs").build(t).key("a"))
                .child(SearchField::new(&TextEdit::new("")).placeholder("Search labs").label("Labs").build(t).key("b"))
        }
        let rt = mount(both()[0], view);
        let named = |parent: &str| inside(&rt, parent, "input").label;
        assert_eq!(named("a").as_deref(), Some("Search labs"));
        assert_eq!(named("b").as_deref(), Some("Labs"));
    }

    #[test]
    fn forms_search_clear_runs_on_clear() {
        let mut rt = mount(both()[0], search_clear);
        click(&mut rt, "clear");
        assert_eq!(rt.state.log, ["clear"]);
    }

    fn filter_view(t: Theme<'static>) -> El {
        let mut on = TextEdit::new("");
        on.focused = true;
        row()
            .gap(SPACE.md)
            .child(FilterField::new(&TextEdit::new("")).placeholder("Filter").width(200.0).build(t).key("rest"))
            .child(FilterField::new(&on).placeholder("Filter").width(200.0).build(t).key("focus"))
            .child(FilterField::new(&TextEdit::new("api")).placeholder("Filter").width(200.0).build(t).key("filled"))
    }

    #[test]
    fn forms_filter_is_quiet_at_rest_and_ringed_when_focused() {
        for t in both() {
            let rt = mount(t, filter_view);
            let c = &t.k.c;
            let (rest, focus) = (info(&rt, "rest"), info(&rt, "focus"));
            assert_eq!((rest.rect[2], rest.rect[3], rest.radius), (200.0, FILTER_H, RADIUS.md));
            assert_eq!(rest.fill, Color::TRANSPARENT);
            assert_eq!(rest.border_color.unwrap_or(Color::TRANSPARENT), Color::TRANSPARENT);
            assert_eq!(focus.fill, c.hover);
            assert_eq!(focus.border_color, Some(c.border_focus));
        }
    }

    #[test]
    fn forms_filter_clear_is_a_20_pt_button_with_text_only() {
        for t in both() {
            let rt = mount(t, filter_view);
            let clear = inside(&rt, "filled", "clear");
            assert_eq!((clear.role, clear.label.as_deref()), ("button", Some(CLEAR_FILTER)));
            assert_eq!((clear.rect[2], clear.rect[3], clear.radius), (CLEAR_SIDE, CLEAR_SIDE, FILTER_CLEAR_RADIUS));
            let (frame, p) = (info(&rt, "filled"), info(&rt, "rest").path);
            assert_eq!(frame.rect[0] + frame.rect[2] - (clear.rect[0] + clear.rect[2]), FILTER_PR);
            assert!(!rt.elements().into_iter().any(|e| e.key.as_deref() == Some("clear") && e.path.starts_with(&p)));
            assert!(inside(&rt, "filled", "leading").rect[2] > 0.0);
        }
    }

    #[test]
    fn forms_filter_clear_runs_on_clear() {
        fn view(t: Theme<'static>) -> El {
            FilterField::new(&TextEdit::new("api"))
                .placeholder("Filter")
                .on_clear(|s: &mut crate::elements::testing::Mounted, _: &mut Tx| s.log.push("clear"))
                .build(t)
        }
        let mut rt = mount(both()[0], view);
        click(&mut rt, "clear");
        assert_eq!(rt.state.log, ["clear"]);
    }
}
