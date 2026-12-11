//! [`DiffToolbar`]: the row above a diff (S19, T90).
//!
//! A 32 pt row of the few things a reader of a diff changes: how it lays out (Unified or
//! Split, joined as one [`ButtonGroup`]), whether long lines wrap, which file is in sight
//! ("File 2 of 5" in tabular digits, with Previous file and Next file), and Collapse all /
//! Expand all. Props in, callbacks out: the app holds the `DiffState`, hands the toolbar what it
//! shows and runs what was pressed.
//!
//! ```ignore
//! // `diff` is the app's `DiffState`; `spot` its `FileInSight`, told of every jump and of
//! // what the viewer reports through `on_visible_file`.
//! let bar = DiffToolbar::new("diff-bar")
//!     .mode(s.diff.mode())
//!     .wrap(s.diff.wrap())
//!     .file(s.spot.file(), s.diff.files().len())
//!     .all_collapsed(all_collapsed(&s.diff))
//!     .on_mode(|s: &mut App, mode, _| s.diff.set_mode(mode))
//!     .on_wrap(|s: &mut App, wrap, _| s.diff.set_wrap(wrap))
//!     .on_file(|s: &mut App, forward, tx| s.step_file(forward, tx))
//!     .on_fold_all(|s: &mut App, collapse, _| set_all_collapsed(&mut s.diff, collapse))
//!     .build(t);
//! ```
//!
//! - **Layout**: Unified and Split are one control (a `group` named "Layout" of two buttons,
//!   the current one pressed). Pressing one runs `on_mode` with its mode, whatever is current.
//! - **Wrap** is a toggle button named "Wrap lines" that reads as pressed while the diff wraps;
//!   pressing it runs `on_wrap` with the opposite of [`wrap`](DiffToolbar::wrap).
//! - **Files**: [`file`](DiffToolbar::file) says which file is in sight (0-based) of how many.
//!   The position reads "File 2 of 5" and is not drawn with no files. With one file or none
//!   Previous file and Next file are off; otherwise they run `on_file` with `forward`, and the
//!   app steps with [`step_file`] (which wraps) and scrolls there. [`FileInSight`] keeps which
//!   file that is: the one a jump went to, even when rune-kit reports another at the top.
//! - **Fold**: the button reads "Collapse all", or "Expand all" while
//!   [`all_collapsed`](DiffToolbar::all_collapsed) says every file is folded; pressing it runs
//!   `on_fold_all` with `collapse` the opposite. It is off with no files. The app folds with
//!   [`set_all_collapsed`].
//! - **No callback, no control**: a control whose callback is not set is drawn off.
//! - **Direction**: the row follows the locale; under right to left the first part is on the
//!   right. The diff under it never mirrors.
//! - **Accessibility**: a `toolbar` named "Diff options" holding the layout group and the
//!   buttons, each named once (the icon buttons by their action).
//!
//! Keyed `<key>`; its parts `<key>-layout` (the group), `<key>-unified`, `<key>-split`,
//! `<key>-wrap`, `<key>-position`, `<key>-previous`, `<key>-next` and `<key>-fold`.

use std::rc::Rc;

use rune::{El, Tx, el, row, text};
use rune_kit::{Acts, Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};
use sleipnir_i18n::t;
use sleipnir_ui::content::diff::{DiffMode, DiffState};
use sleipnir_ui::elements::{ButtonGroup, GroupItem};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::icons;

use crate::find::{BAR_H, flow, rtl};

/// The row's height: the find bar's.
pub const TOOLBAR_H: f32 = BAR_H;
/// Before the first part and after the last.
const PAD: f32 = SPACE.sm;
/// Between the layout group, the wrap button, the position and the fold button.
const GAP: f32 = SPACE.sm;
/// Between Previous file and Next file.
const STEP_GAP: f32 = SPACE.xxs;

/// Pressing a layout segment, over the app's state: the segment and its mode in, the segment
/// with its press out.
type ModeHook = Box<dyn Fn(GroupItem, DiffMode) -> GroupItem>;
/// Pressing a button that flips a flag: its actions and the value to hand the app in, the
/// actions with the press added.
type FlagHook = Box<dyn Fn(Acts, bool) -> Acts>;

/// `DiffToolbar::new("diff-bar").mode(..).wrap(..).file(..).all_collapsed(..).on_mode(..).build(t)`.
pub struct DiffToolbar {
    key: String,
    mode: DiffMode,
    wrap: bool,
    visible: usize,
    count: usize,
    all_collapsed: bool,
    on_mode: Option<ModeHook>,
    on_wrap: Option<FlagHook>,
    on_file: Option<FlagHook>,
    on_fold_all: Option<FlagHook>,
}

impl DiffToolbar {
    /// A toolbar keyed `key`, Unified, not wrapping, over no files, with nothing wired.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            mode: DiffMode::Unified,
            wrap: false,
            visible: 0,
            count: 0,
            all_collapsed: false,
            on_mode: None,
            on_wrap: None,
            on_file: None,
            on_fold_all: None,
        }
    }

    /// The layout the diff is in: its button is the pressed one.
    pub fn mode(mut self, mode: DiffMode) -> Self {
        self.mode = mode;
        self
    }

    /// Whether the diff wraps long lines.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// The file in sight (`visible`, 0-based) of `count`.
    pub fn file(mut self, visible: usize, count: usize) -> Self {
        self.visible = visible;
        self.count = count;
        self
    }

    /// Whether every file is folded (`all_collapsed(&DiffState)`): the fold button then offers
    /// to expand.
    pub fn all_collapsed(mut self, all: bool) -> Self {
        self.all_collapsed = all;
        self
    }

    /// A layout button was pressed: run with its mode.
    pub fn on_mode<S: 'static>(mut self, f: impl Fn(&mut S, DiffMode, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.on_mode = Some(Box::new(move |item, mode| {
            let f = f.clone();
            item.on_press(move |s: &mut S, tx: &mut Tx| f(s, mode, tx))
        }));
        self
    }

    /// Wrap was pressed: run with the value the diff should take (the opposite of
    /// [`wrap`](Self::wrap)).
    pub fn on_wrap<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_wrap = Some(flag(f));
        self
    }

    /// Previous file (`forward` false) or Next file (true) was pressed. Never run with one file
    /// or none.
    pub fn on_file<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_file = Some(flag(f));
        self
    }

    /// Collapse all (`collapse` true) or Expand all (false) was pressed. Never run with no
    /// files.
    pub fn on_fold_all<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_fold_all = Some(flag(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    pub(crate) fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, mode, wrap, visible, count, all_collapsed, on_mode, on_wrap, on_file, on_fold_all } = self;
        let part = |name: &str| format!("{key}-{name}");

        let segment = |name: &str, label: &'static str, of: DiffMode| {
            let item = GroupItem::new(label).key(part(name)).selected(mode == of);
            match &on_mode {
                Some(wire) => wire(item, of),
                None => item.disabled(true),
            }
        };
        let layout = ButtonGroup::new(t!("editor.diff.toolbar.layout"))
            .item(segment("unified", t!("editor.diff.toolbar.unified"), DiffMode::Unified))
            .item(segment("split", t!("editor.diff.toolbar.split"), DiffMode::Split))
            .build(t)
            .key(part("layout"));

        let wrap_button = icon_button(t, part("wrap"), &icons::TEXT_WRAP, t!("editor.diff.toolbar.wrap"), Some(wrap), wire(&on_wrap, !wrap));

        let steps = count > 1;
        let step = |name: &str, glyph, label: &'static str, forward: bool| {
            icon_button(t, part(name), glyph, label, None, wire(&on_file, forward).filter(|_| steps))
        };
        let steps_row = row()
            .key(part("steps"))
            .gap(STEP_GAP)
            .center_y()
            .child(step("previous", t.k.glyph.chevron_up, t!("editor.diff.toolbar.previous_file"), false))
            .child(step("next", t.k.glyph.chevron_down, t!("editor.diff.toolbar.next_file"), true));

        let fold_label = if all_collapsed { t!("editor.diff.toolbar.expand_all") } else { t!("editor.diff.toolbar.collapse_all") };
        let fold_acts = wire(&on_fold_all, !all_collapsed).filter(|_| count > 0);
        let enabled = fold_acts.is_some();
        let fold = Button::new(fold_label)
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Regular)
            .disabled(!enabled)
            .build(t.k)
            .key(part("fold"))
            .press_on_return();
        let fold = fold_acts.unwrap_or_default().apply(fold, enabled);

        let mut bar = row()
            .key(key.clone())
            .role("toolbar")
            .label(t!("editor.diff.toolbar.label"))
            .dir(flow(rtl))
            .w_full()
            .h(TOOLBAR_H)
            .px(PAD)
            .gap(GAP)
            .center_y()
            .child(layout)
            .child(wrap_button)
            .child(el().key(part("room")).grow(1.0).a11y_hidden());
        if let Some((n, total)) = file_position(visible, count) {
            let digits = t.tabular(t.font(TextRole::Meta));
            bar = bar.child(text(t!("editor.diff.toolbar.file", n = n, total = total)).key(part("position")).font(digits).color(t.muted()));
        }
        bar.child(steps_row).child(fold)
    }
}

/// A callback that takes a flag, as the hook that adds it to a button's actions.
fn flag<S: 'static>(f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> FlagHook {
    let f = Rc::new(f);
    Box::new(move |mut acts, value| {
        let f = f.clone();
        acts.press_tx(move |s: &mut S, tx: &mut Tx| f(s, value, tx));
        acts
    })
}

/// The actions that run the hook with `value`, or none when the app set no callback.
fn wire(hook: &Option<FlagHook>, value: bool) -> Option<Acts> {
    hook.as_ref().map(|h| h(Acts::new(), value))
}

/// A ghost icon button named `name`, pressed through `acts` when there are some; `pressed` makes
/// it a toggle.
fn icon_button(t: Theme, key: String, glyph: &'static rune::Icon, name: &'static str, pressed: Option<bool>, acts: Option<Acts>) -> El {
    let enabled = acts.is_some();
    let mut b = IconButton::new(glyph).variant(IconButtonVariant::Ghost).control_size(ControlSize::Regular).label(name).help(name).disabled(!enabled);
    if let Some(on) = pressed {
        b = b.pressed(on);
    }
    let b = b.build(t.k).key(key).press_on_return();
    acts.unwrap_or_default().apply(b, enabled)
}

/// Which file is in sight, as the reader counts: its 1-based number and how many there are. A
/// `visible` past the end is the last file; none with no files.
pub fn file_position(visible: usize, count: usize) -> Option<(usize, usize)> {
    (count > 0).then(|| (visible.min(count - 1) + 1, count))
}

/// The file Previous (`forward` false) or Next (true) goes to from `visible` (0-based), past
/// the last to the first and before the first to the last. None with fewer than two files:
/// there is nowhere to go. A `visible` past the end is the last file.
pub fn step_file(visible: usize, count: usize, forward: bool) -> Option<usize> {
    if count < 2 {
        return None;
    }
    let at = visible.min(count - 1);
    Some(if forward { (at + 1) % count } else { (at + count - 1) % count })
}

/// Which file is in sight, for the toolbar's position and its steps: the file a jump went to
/// until the reader scrolls away from it.
///
/// rune-kit reports the file whose rows are at the top of the view (`on_visible_file`). After a
/// jump that is not always the file jumped to: a last file too short to reach the top leaves
/// the one before it there, and the position would name that one and Next go back to the same
/// file. So the app tells this both: [`jump`](Self::jump) when it scrolls to a file (a toolbar
/// step, a find match), [`seen`](Self::seen) with each report.
///
/// - A jump starts from the file last reported at the top (not the one named): a jump to that
///   file holds nothing, since rune-kit does not report it again.
/// - A report on the way to the jump's file (from where it started, or the last report on the
///   way, up to but not that file) keeps naming the jump's file.
/// - A report of the jump's file, or one that goes back or past it, is the reader's scrolling:
///   what is in sight is named again.
/// - With no report the jump's file stays named: the top has not moved since the jump, so what
///   rune-kit would report is still the file it started from.
///
/// ```ignore
/// .on_file(|s: &mut App, forward, tx| if let Some(to) = step_file(s.spot.file(), count, forward) {
///     s.spot.jump(to);
///     s.diff.scroll_to_file(to, tx);
/// })
/// // and on the viewer:
/// .on_visible_file(|s: &mut App, file| s.spot.seen(file))
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileInSight {
    file: usize,
    /// The file rune-kit last reported at the top.
    top: usize,
    /// While a jump is on its way: the last file reported along it (where it started, at first).
    along: Option<usize>,
}

impl FileInSight {
    /// The file in sight (0-based): what [`DiffToolbar::file`] shows and [`step_file`] steps from.
    pub fn file(&self) -> usize {
        self.file
    }

    /// The app scrolled to `file`: it is in sight until the reader scrolls away.
    pub fn jump(&mut self, file: usize) {
        self.along = (file != self.top).then_some(self.top);
        self.file = file;
    }

    /// The viewer reported `file` at the top (`on_visible_file`).
    pub fn seen(&mut self, file: usize) {
        self.top = file;
        let on_the_way = self.along.is_some_and(|at| {
            let to = self.file;
            (at <= file && file < to) || (to < file && file <= at)
        });
        if on_the_way {
            self.along = Some(file);
        } else {
            self.along = None;
            self.file = file;
        }
    }
}

/// Whether every file of `state` is folded to its header: true only with at least one file.
pub fn all_collapsed(state: &DiffState) -> bool {
    let count = state.files().len();
    count > 0 && (0..count).all(|file| state.collapsed(file))
}

/// Folds every file of `state` to its header (`collapse`), or opens them all.
pub fn set_all_collapsed(state: &mut DiffState, collapse: bool) {
    for file in 0..state.files().len() {
        state.set_collapsed(file, collapse);
    }
}

#[cfg(test)]
mod tests;
