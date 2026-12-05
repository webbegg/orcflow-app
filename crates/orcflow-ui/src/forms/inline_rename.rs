//! InlineRename: a title that becomes a field in the same place (opencode's session and terminal
//! tab rename). The label and the field share one box, one font and one text origin, so
//! starting or ending the rename moves nothing.
//!
//! The app owns a [`RenameState`] and passes it in; the component holds none. Name the state with
//! [`InlineRename::state`] and the component runs the machine itself, calling back with what
//! happened:
//!
//! ```ignore
//! InlineRename::new("title", &s.rename, &s.name)
//!     .state(|s: &mut App| &mut s.rename)
//!     .on_commit(|s: &mut App, name, _| s.name = name)
//!     .build(t)
//! ```
//!
//! Without `.state` it only draws (the gallery's specimens): the label, or the field on the
//! state's draft.
//!
//! Enter commits, Escape restores, and so does an emptied field; leaving the field (blur)
//! commits. Only a trimmed, non-empty draft that differs from the title commits; any other end
//! gives the title back and calls [`InlineRename::on_cancel`].

use std::rc::Rc;

use rune::{El, Key, KeyEvent, TextEdit, Tx, edit_access, row};
use rune_kit::TextInput;

use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

/// The accessible name of the field while renaming.
const FIELD_LABEL: &str = "Rename";

/// How far in a plain field starts its text when the kit sets no field metrics of its own, and
/// the least it ever does (the 6 pt gap after the field's leading spacer).
const FIELD_TEXT_INSET: f32 = SPACE.sm;
const FIELD_TEXT_INSET_MIN: f32 = 6.0;

/// Where a plain field of the theme's kit starts its text.
fn text_inset(t: Theme) -> f32 {
    t.k.metrics.field.map_or(FIELD_TEXT_INSET, |m| m.padding_x).max(FIELD_TEXT_INSET_MIN)
}

/// How a rename ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The trimmed draft, which is not empty and differs from the title.
    Committed(String),
    /// Ended with nothing to change: Escape, an emptied or unchanged draft. The title stays.
    Restored,
    /// There was no rename to end (a blur after Enter, say).
    Idle,
}

/// Where a rename stands: not started, or editing a draft of the title it started from.
///
/// Idle → [`start`](Self::start) → Editing → [`commit`](Self::commit) (Enter, blur) or
/// [`cancel`](Self::cancel) (Escape) → Idle. The draft is a [`TextEdit`] the field edits in
/// place; it is kept while idle so the field always has one to bind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RenameState {
    /// The title the rename started from; `Some` while editing.
    from: Option<String>,
    draft: TextEdit,
}

impl RenameState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_editing(&self) -> bool {
        self.from.is_some()
    }

    /// The title the rename started from, while editing.
    pub fn from(&self) -> Option<&str> {
        self.from.as_deref()
    }

    /// What the field holds now.
    pub fn draft(&self) -> &str {
        &self.draft.text
    }

    /// The field's text, for [`TextInput::on_edit`] in a view that builds the field itself.
    pub fn edit_mut(&mut self) -> &mut TextEdit {
        &mut self.draft
    }

    /// Starts editing `title`, all of it selected and the field focused. A rename already
    /// open keeps its draft; returns whether this call started one.
    pub fn start(&mut self, title: &str) -> bool {
        if self.is_editing() {
            return false;
        }
        let mut draft = TextEdit::new(title);
        draft.set_selection(0, draft.text.len());
        draft.focused = true;
        self.draft = draft;
        self.from = Some(title.to_owned());
        true
    }

    /// Enter, or the field losing focus: ends the rename, committing a trimmed, non-empty draft
    /// that differs from the title it started from.
    pub fn commit(&mut self) -> Outcome {
        let Some(from) = self.from.take() else {
            return Outcome::Idle;
        };
        let next = self.draft.text.trim();
        let outcome = if next.is_empty() || next == from.trim() { Outcome::Restored } else { Outcome::Committed(next.to_owned()) };
        self.draft = TextEdit::default();
        outcome
    }

    /// Escape: ends the rename and gives the title back.
    pub fn cancel(&mut self) -> Outcome {
        if self.from.take().is_none() {
            return Outcome::Idle;
        }
        self.draft = TextEdit::default();
        Outcome::Restored
    }
}

type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut RenameState>;
type OnCommit<S> = Rc<dyn Fn(&mut S, String, &mut Tx)>;
type OnEnd<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// What a rename's events do over the app's state `S`.
struct Hooks<S> {
    access: Access<S>,
    commit: Option<OnCommit<S>>,
    cancel: Option<OnEnd<S>>,
    start: Option<OnEnd<S>>,
}

impl<S> Clone for Hooks<S> {
    fn clone(&self) -> Self {
        Self { access: self.access.clone(), commit: self.commit.clone(), cancel: self.cancel.clone(), start: self.start.clone() }
    }
}

impl<S> Hooks<S> {
    /// Runs `end` on the state, then the callback its outcome calls for.
    fn finish(&self, s: &mut S, tx: &mut Tx, end: impl FnOnce(&mut RenameState) -> Outcome) {
        match end((self.access)(s)) {
            Outcome::Committed(title) => {
                if let Some(f) = &self.commit {
                    f(s, title, tx);
                }
            }
            Outcome::Restored => {
                if let Some(f) = &self.cancel {
                    f(s, tx);
                }
            }
            Outcome::Idle => {}
        }
    }

    fn begin(&self, s: &mut S, tx: &mut Tx, title: &str) {
        if (self.access)(s).start(title)
            && let Some(f) = &self.start
        {
            f(s, tx);
        }
    }
}

/// `InlineRename::new("title", &state, "Quarterly plan").state(..).on_commit(..).build(t)`.
/// `S` is the app's state once [`state`](InlineRename::state) names it.
pub struct InlineRename<S = ()> {
    key: String,
    editing: bool,
    draft: TextEdit,
    title: String,
    width: Option<f32>,
    height: Option<f32>,
    on_press: bool,
    hooks: Option<Hooks<S>>,
}

impl InlineRename {
    /// A title that renames in place. `key` is the element's key, so the label and the field are
    /// one element for the view; `state` is where the app's rename stands.
    pub fn new(key: impl Into<String>, state: &RenameState, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            editing: state.is_editing(),
            draft: state.draft.clone(),
            title: title.into(),
            width: None,
            height: None,
            on_press: false,
            hooks: None,
        }
    }

    /// Names where the app keeps its [`RenameState`]; the component then runs the machine on it
    /// and calls back with what happened.
    pub fn state<S: 'static>(self, access: impl for<'a> Fn(&'a mut S) -> &'a mut RenameState + 'static) -> InlineRename<S> {
        InlineRename {
            key: self.key,
            editing: self.editing,
            draft: self.draft,
            title: self.title,
            width: self.width,
            height: self.height,
            on_press: self.on_press,
            hooks: Some(Hooks { access: Rc::new(access), commit: None, cancel: None, start: None }),
        }
    }
}

impl<S: 'static> InlineRename<S> {
    /// The box's width, label and field alike; by default it fills its parent.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// The box's height, label and field alike; by default the theme's control height.
    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    /// A single press on the label starts the rename, where by default a double-click does (a
    /// label inside a row that a press selects keeps its press).
    pub fn start_on_press(mut self) -> Self {
        self.on_press = true;
        self
    }

    /// A new title was committed: Enter or blur on a trimmed, non-empty draft that differs.
    pub fn on_commit(mut self, f: impl Fn(&mut S, String, &mut Tx) + 'static) -> Self {
        if let Some(h) = &mut self.hooks {
            h.commit = Some(Rc::new(f));
        }
        self
    }

    /// The rename ended with the title as it was: Escape, an emptied or unchanged draft.
    pub fn on_cancel(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        if let Some(h) = &mut self.hooks {
            h.cancel = Some(Rc::new(f));
        }
        self
    }

    /// The label was double-clicked (or pressed, with [`start_on_press`](Self::start_on_press))
    /// and the field took its place.
    pub fn on_start(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        if let Some(h) = &mut self.hooks {
            h.start = Some(Rc::new(f));
        }
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let height = self.height.unwrap_or(t.metrics().control_h);
        let font = t.font(TextRole::Row);
        let mut root = row().key(self.key).h(height).center_y().radius(RADIUS.sm);
        root = match self.width {
            Some(w) => root.w(w),
            None => root.w_full(),
        };
        if self.editing {
            let mut field = TextInput::new(&self.draft).plain().width(None).height(height).text_style(font).label(FIELD_LABEL);
            if let Some(h) = self.hooks {
                let (access, commit, cancel) = (h.access.clone(), h.clone(), h.clone());
                let blur = h.clone();
                field = field
                    .on_edit(edit_access(move |s: &mut S| access(s).edit_mut()))
                    .on_submit(move |s: &mut S, tx: &mut Tx| commit.finish(s, tx, RenameState::commit))
                    .on_blur(move |s: &mut S, tx: &mut Tx| blur.finish(s, tx, RenameState::commit))
                    .on_key(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
                        let escape = k.key == Key::Escape;
                        if escape {
                            cancel.finish(s, tx, RenameState::cancel);
                        }
                        escape
                    });
            }
            // The editing cue is a fill and a hairline ring: neither takes room.
            return root
                .fill(c.layer_02)
                .box_shadow(rune::Shadow { spread: t.hair, color: t.border(), ..rune::Shadow::default() })
                .child(field.build(t.k).key("field").grow(1.0));
        }
        // The text starts where the field's does.
        let text = t.typeset(TextRole::Row, self.title.clone()).key("label").truncate().a11y_hidden();
        root = root.role("group").label(self.title.clone()).pl(text_inset(t)).child(text);
        if let Some(h) = self.hooks {
            let title = self.title;
            root = if self.on_press {
                root.on_press_tx(move |s: &mut S, tx: &mut Tx| h.begin(s, tx, &title))
            } else {
                root.on_double_press_tx(move |s: &mut S, tx: &mut Tx| h.begin(s, tx, &title))
            };
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};
    use rune::{Cx, Env, KeyEvent, Mods, Runtime, col};

    const TITLE: &str = "Quarterly plan";

    fn at_rest(t: Theme<'static>) -> El {
        InlineRename::new("title", &RenameState::new(), TITLE).build(t)
    }

    fn while_editing(t: Theme<'static>) -> El {
        let mut s = RenameState::new();
        s.start(TITLE);
        InlineRename::new("title", &s, TITLE).build(t)
    }

    /// The app a rename runs in: its title, its rename, and what the callbacks did.
    struct App {
        t: Theme<'static>,
        name: String,
        rename: RenameState,
        log: Vec<String>,
        /// Whether a single press starts the rename.
        press: bool,
    }

    fn app_view(s: &App, _: &mut Cx<App>) -> El {
        let rename = InlineRename::new("title", &s.rename, &s.name)
            .state(|s: &mut App| &mut s.rename)
            .on_start(|s: &mut App, _| s.log.push("start".into()))
            .on_commit(|s: &mut App, title, _| {
                s.log.push(format!("commit {title}"));
                s.name = title;
            })
            .on_cancel(|s: &mut App, _| s.log.push("cancel".into()));
        col().items_start().child(if s.press { rename.start_on_press() } else { rename }.build(s.t))
    }

    fn app(t: Theme<'static>) -> Runtime<App> {
        let state = App { t, name: TITLE.into(), rename: RenameState::new(), log: Vec::new(), press: false };
        let mut rt = Runtime::new(state, app_view, (480.0, 360.0), Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt
    }

    fn double_click(rt: &mut Runtime<App>) {
        let r = info(rt, "title").rect;
        let (x, y) = (r[0] + 20.0, r[1] + r[3] / 2.0);
        for _ in 0..2 {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        }
        rt.frame(0.0);
    }

    fn key(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.0);
    }

    fn editing_app(t: Theme<'static>) -> Runtime<App> {
        let mut rt = app(t);
        double_click(&mut rt);
        rt
    }

    #[test]
    fn forms_rename_field_sits_where_the_label_was() {
        for t in both() {
            let (rest, edit) = (mount(t, at_rest), mount(t, while_editing));
            let (a, b) = (info(&rest, "title"), info(&edit, "title"));
            assert_eq!(a.rect, b.rect, "the box does not move or change size");
            assert_eq!(a.rect[3], t.metrics().control_h);
            // The text starts at the same point and is set in the same font.
            let (label, input) = (inside(&rest, "title", "label"), inside(&edit, "title", "input"));
            assert_eq!((label.rect[0], label.rect[1], label.rect[3]), (input.rect[0], input.rect[1], input.rect[3]));
            assert_eq!(label.text.as_deref(), input.text.as_deref());
            let font = |e: &rune::ElementInfo| e.text_style.as_ref().map(|s| (s.size, s.weight));
            assert_eq!(font(&label), font(&input));
            assert!(input.focused, "typing can start at once");
            assert_eq!(input.label.as_deref(), Some(FIELD_LABEL));
        }
    }

    #[test]
    fn forms_rename_label_is_named_by_its_title_and_the_field_by_rename() {
        let rt = mount(both()[0], at_rest);
        let title = info(&rt, "title");
        assert_eq!(title.label.as_deref(), Some(TITLE));
        assert!(crate::elements::testing::a11y(&rt, "label").is_none(), "the title is not read twice");
    }

    #[test]
    fn forms_rename_double_click_starts_editing_and_says_so() {
        for t in both() {
            let rt = editing_app(t);
            assert!(rt.state.rename.is_editing());
            assert_eq!(rt.state.log, ["start"]);
            assert!(info(&rt, "input").focused);
        }
    }

    #[test]
    fn forms_rename_a_single_press_does_not_start_it_unless_asked() {
        let mut rt = app(both()[0]);
        let r = info(&rt, "title").rect;
        rt.pointer_down(r[0] + 20.0, r[1] + 10.0);
        rt.pointer_up(r[0] + 20.0, r[1] + 10.0);
        rt.frame(0.0);
        assert!(!rt.state.rename.is_editing() && rt.state.log.is_empty());
    }

    #[test]
    fn forms_rename_start_on_press_starts_on_a_single_press() {
        let mut rt = app(both()[0]);
        rt.state.press = true;
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
        let r = info(&rt, "title").rect;
        rt.pointer_down(r[0] + 20.0, r[1] + 10.0);
        rt.pointer_up(r[0] + 20.0, r[1] + 10.0);
        rt.frame(0.0);
        assert!(rt.state.rename.is_editing());
        assert_eq!(rt.state.log, ["start"]);
    }

    #[test]
    fn forms_rename_enter_commits_what_was_typed_trimmed() {
        let mut rt = editing_app(both()[1]);
        rt.paste("  Budget  ");
        rt.frame(0.0);
        assert_eq!(rt.state.rename.draft(), "  Budget  ", "the paste replaced the selected title");
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["start", "commit Budget"]);
        assert_eq!(rt.state.name, "Budget");
        assert!(!rt.state.rename.is_editing());
        assert_eq!(info(&rt, "title").label.as_deref(), Some("Budget"), "the label is back, with the new title");
    }

    #[test]
    fn forms_rename_enter_on_the_same_or_an_emptied_title_restores() {
        let mut rt = editing_app(both()[0]);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["start", "cancel"], "nothing changed");
        double_click(&mut rt);
        rt.paste("   ");
        rt.frame(0.0);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.log, ["start", "cancel", "start", "cancel"]);
        assert_eq!(rt.state.name, TITLE);
    }

    #[test]
    fn forms_rename_escape_restores_the_title() {
        let mut rt = editing_app(both()[0]);
        rt.paste("Something else");
        rt.frame(0.0);
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.log, ["start", "cancel"]);
        assert_eq!((rt.state.name.as_str(), rt.state.rename.is_editing()), (TITLE, false));
    }

    #[test]
    fn forms_rename_a_blur_after_enter_or_escape_does_nothing_more() {
        for end in [Key::Enter, Key::Escape] {
            let mut rt = editing_app(both()[0]);
            rt.paste("Roadmap");
            rt.frame(0.0);
            key(&mut rt, end.clone());
            let after = rt.state.log.clone();
            rt.update(|_, tx| tx.blur());
            rt.frame(0.0);
            assert_eq!(rt.state.log, after, "{end:?}: the blur that follows ends nothing again");
            assert_eq!(after.len(), 2, "{after:?}");
        }
    }

    #[test]
    fn forms_rename_an_unchanged_title_with_edge_spaces_restores() {
        let mut s = RenameState::new();
        s.start("Plan ");
        assert_eq!(s.commit(), Outcome::Restored, "the draft is the title, trimmed or not");
    }

    #[test]
    fn forms_rename_leaving_the_field_commits() {
        let mut rt = editing_app(both()[0]);
        rt.paste("Roadmap");
        rt.frame(0.0);
        rt.update(|_, tx| tx.blur());
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["start", "commit Roadmap"]);
        assert!(!rt.state.rename.is_editing());
    }

    #[test]
    fn forms_rename_without_a_state_only_draws() {
        // The gallery's specimens: no handlers, so a double-click and Enter change nothing.
        for v in [at_rest, while_editing] {
            let rt = mount(both()[0], v);
            assert_eq!(info(&rt, "title").rect[3], both()[0].metrics().control_h);
        }
    }

    fn editing(title: &str, draft: &str) -> RenameState {
        let mut s = RenameState::new();
        assert!(s.start(title));
        s.edit_mut().text = draft.to_owned();
        s
    }

    #[test]
    fn forms_rename_state_starts_idle_and_edits_a_draft_of_the_title() {
        let mut s = RenameState::new();
        assert!(!s.is_editing());
        assert_eq!((s.from(), s.draft()), (None, ""));
        assert!(s.start("Plan"));
        assert!(s.is_editing());
        assert_eq!((s.from(), s.draft()), (Some("Plan"), "Plan"));
        let e = s.edit_mut();
        assert_eq!((e.anchor.min(e.focus), e.anchor.max(e.focus)), (0, 4), "all of it selected");
        assert!(e.focused);
    }

    #[test]
    fn forms_rename_state_a_second_start_keeps_the_open_draft() {
        let mut s = editing("Plan", "Plan B");
        assert!(!s.start("Other"));
        assert_eq!((s.from(), s.draft()), (Some("Plan"), "Plan B"));
    }

    #[test]
    fn forms_rename_state_enter_commits_a_trimmed_changed_draft() {
        let mut s = editing("Plan", "  Plan B \n");
        assert_eq!(s.commit(), Outcome::Committed("Plan B".into()));
        assert!(!s.is_editing());
        assert_eq!(s.draft(), "");
    }

    #[test]
    fn forms_rename_state_an_unchanged_draft_restores_without_a_commit() {
        let mut s = editing("Plan", "Plan");
        assert_eq!(s.commit(), Outcome::Restored);
        let mut s = editing("Plan", " Plan ");
        assert_eq!(s.commit(), Outcome::Restored, "trimming makes it the same");
        assert!(!s.is_editing());
    }

    #[test]
    fn forms_rename_state_an_empty_or_blank_draft_restores() {
        for draft in ["", "   ", "\t\n"] {
            let mut s = editing("Plan", draft);
            assert_eq!(s.commit(), Outcome::Restored, "{draft:?}");
            assert!(!s.is_editing());
        }
    }

    #[test]
    fn forms_rename_state_escape_restores_whatever_was_typed() {
        let mut s = editing("Plan", "Plan B");
        assert_eq!(s.cancel(), Outcome::Restored);
        assert!(!s.is_editing());
        assert_eq!(s.draft(), "");
    }

    #[test]
    fn forms_rename_state_ending_twice_is_idle_the_second_time() {
        // Enter removes the field, and a blur it may still raise must not commit again.
        let mut s = editing("Plan", "Plan B");
        assert_eq!(s.commit(), Outcome::Committed("Plan B".into()));
        assert_eq!(s.commit(), Outcome::Idle);
        assert_eq!(s.cancel(), Outcome::Idle);
        assert_eq!(RenameState::new().commit(), Outcome::Idle);
    }

    #[test]
    fn forms_rename_state_can_start_again_after_ending() {
        let mut s = editing("Plan", "Plan B");
        s.commit();
        assert!(s.start("Plan B"));
        assert_eq!((s.from(), s.draft()), (Some("Plan B"), "Plan B"));
    }

    #[test]
    fn forms_rename_state_keeps_inner_spaces_and_unicode() {
        let mut s = editing("a", "  Plan  de  trabajo ñ ");
        assert_eq!(s.commit(), Outcome::Committed("Plan  de  trabajo ñ".into()));
    }
}
