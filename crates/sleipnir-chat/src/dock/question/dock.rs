//! QuestionDock: the assistant's questions, in the composer's place.
//!
//! Ported from opencode-rune's session-view `dock/question/{mod,classic}.rs` (`face`, `card`,
//! `custom`, `key`; MIT, Copyright (c) 2026 Anomaly; see `NOTICE`), with its session model cut:
//! the questions are plain data ([`Question`]), what the user has picked is the app's
//! [`Answers`], and the face sits in a [`DockFrame`], the composer's own box, so the swap reads
//! as the composer's face changing. Not ported: the minimize chevron, the progress bar, the
//! submit-key setting, `required` fields, the morph (the frame arrives by `motion::presence`)
//! and the composer-integrated variant (D22).
//!
//! ```ignore
//! QuestionDock::new("ask", &app.questions, &app.answers)
//!     .on_answers(|s: &mut App| &mut s.answers)
//!     .on_submit(|s: &mut App, _| s.reply())
//!     .on_dismiss(|s: &mut App, _| s.dismiss())
//!     .build(t)
//! ```
//!
//! - **The face**: the question's *prompt*, a faint "Pick any" under it for a question that takes
//!   several (with the question's `hint`, `Pick any · <hint>`; a hint alone for a single choice), then the *options* as rows: a number mark (1-9, the key that picks it), the label,
//!   a muted description and, once picked, a check. The picked row is raised on an accent wash;
//!   the highlighted one (the keys' place) has the hover fill. An optional "Type your own
//!   answer" row holds a text field (rune-kit's `TextArea` on our tokens; a question with no
//!   options has one whatever it asks). The options scroll inside [`DockFrame`]'s cap, the
//!   prompt and the footer stay. The footer tray holds **Dismiss** (quiet, at the start),
//!   "N of M" (only with several questions), **Back** (past the first question) and **Next**, or
//!   **Submit** on the last, the primary, off until the question has a pick or text. Under
//!   right-to-left text the footer mirrors ([`footer_order`]) and each row lays out from the
//!   right.
//! - **State and callbacks**: the app owns [`Answers`]; [`on_answers`](QuestionDock::on_answers)
//!   says where it lives, and the dock changes it through its pure transitions
//!   ([`Answers::apply`]) on every press and key. [`on_submit`](QuestionDock::on_submit) runs
//!   when the last question is answered (the app reads [`Answers::texts`]) and
//!   [`on_dismiss`](QuestionDock::on_dismiss) on Escape or Dismiss. Without `on_answers` the
//!   dock is a picture: the rows and buttons are drawn, and nothing presses.
//! - **No default answer**: the dock takes the composer's place, so a key typed for the
//!   composer as it appears reaches the dock, and it must not answer. A question shows with no
//!   row highlighted (unless it already holds an answer, then that row), and Enter, Space and
//!   the primary modifier with Enter choose nothing until the user has moved to a row (Up or
//!   Down), pressed one or typed its digit; Enter goes on from no row only with what the
//!   question already has. The same holds on the next question, which opens with none. What
//!   this does not catch: a digit or an arrow typed for the composer is a choice here, so
//!   "step 1" then Enter, typed as the dock arrives, answers row 1. An app that asks something
//!   with consequences confirms it after the answer.
//! - **Keys**: the table in the [module doc](super), from [`keys::route`].
//!   Focus lands on the options when the dock appears (without a ring: the highlight shows
//!   the place, when there is one; ask again with
//!   `tx.focus_when_shown(`[`options_key`]`(key), false)`). One Tab
//!   stop holds the options, with the highlighted row (if any) as its active descendant, then
//!   the footer's buttons. Escape and the primary modifier with Enter also work from a footer
//!   button, whose own Enter and Space press it. A held Enter acts once. The custom field takes
//!   its own keys ([`keys::field_key`]); an input method's composition
//!   acts on nothing.
//! - **Accessibility**: the [`DockFrame`] is a `dialog` named by the prompt (or "Question" for a
//!   blank one); the options are a `radiogroup` (a `group` for "Pick any") named by the prompt,
//!   each row a `radio` (`checkbox`) named by its label, described by its description, `checked`
//!   when picked; the custom row is named "Type your own answer" and holds a text field named by
//!   its placeholder. The words, the marks and the check inside a row are hidden from the tree.
//! - **Caps**: the strings are the assistant's and unbounded, so each is cut before it is text
//!   or a name: the prompt and an option's
//!   description keep their start within the log's byte cap (a `…` where it was cut); an option's
//!   label, and the names the dialog, the options group and a row carry (and a row's
//!   description for a reader), are one line of at most `LINE_MAX` characters; at most
//!   [`OPTIONS_MAX`](super::OPTIONS_MAX) options are built, the ones past it dropped.
//! - **Reduce Motion**: the face moves nothing of its own; the frame's arrival is a crossfade
//!   in place.
//!
//! Keyed `<key>` (the dock) and `<key>-box` (the frame), `<key>-face`, `<key>-head`,
//! `<key>-prompt`, `<key>-hint`, `<key>-scroll`, `<key>-options` (the group), `<key>-option-<i>`
//! (a row, with `-wash`, `-cursor`, `-chip`, `-mark`, `-words`, `-label`, `-description` and
//! `-check` inside), `<key>-custom` (its row, with the same parts, `-field` for the text area
//! and `-field-box`), `<key>-footer`, `<key>-dismiss`, `<key>-room`, `<key>-position`,
//! `<key>-back`, `<key>-next` and `<key>-submit`. Stateless. Strings: `chat.dock.question.*`.

use std::any::Any;
use std::rc::Rc;

use rune::{El, KeyEvent, Tx, col, el, icon, row};
use rune_kit::{TextArea, TextAreaMetrics};
use sleipnir_i18n::t;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::scroller::{Bar, scroller};

use super::keys::{self, Action};
use super::{Answers, Outcome, Question, cap};
use crate::composer::chips::in_reading_order;
use crate::dock::DockFrame;
use crate::{flow, rtl};

/// The face's inset from the box's sides, and the room above the prompt and below the options.
const PAD: f32 = SPACE.md;
/// Between the prompt and its hint.
const HEAD_GAP: f32 = SPACE.xs;
/// Between the rows, and the room around them that the raised row's shadow needs inside the
/// scroll's clip.
const LIST_GAP: f32 = SPACE.xs;
const LIST_PAD: f32 = SPACE.xs;
/// A row's insets, and the gap between its mark, words and check.
const ROW_PX: f32 = SPACE.md;
const ROW_PY: f32 = SPACE.sm;
const ROW_GAP: f32 = SPACE.sm;
/// Between a row's label and its description.
const WORDS_GAP: f32 = SPACE.xxs;
/// The number mark's side, and the check's.
const MARK_SIDE: f32 = 20.0;
const CHECK_SIDE: f32 = 16.0;
/// The footer tray's insets and the gap between its items.
const FOOTER_PX: f32 = SPACE.sm;
const FOOTER_PY: f32 = SPACE.sm;
const FOOTER_GAP: f32 = SPACE.sm;
/// The custom answer's field grows to this many lines, then scrolls inside, and to this height
/// (its padding included).
const FIELD_MAX_ROWS: usize = 8;
pub const FIELD_MAX_H: f32 = 128.0;

/// The key the options group has: where focus goes when the dock appears and where it returns
/// to. `key` is the dock's.
pub fn options_key(key: &str) -> String {
    part(key, "options")
}

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// The footer's children, left to right: `leading` (Dismiss), `room` (the empty stretch that
/// pushes the rest to the end), then `trailing` (the position, Back, Next or Submit). Under
/// right-to-left text (`rtl`) the row runs the other way: the same order read from the right.
pub fn footer_order<T>(rtl: bool, leading: Vec<T>, room: T, trailing: Vec<T>) -> Vec<T> {
    let mut all = leading;
    all.push(room);
    all.extend(trailing);
    in_reading_order(rtl, all)
}

/// Where the app keeps the answers, as `on_answers` was given it.
type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut Answers>;
/// A callback of the app's, as `on_submit` and `on_dismiss` were given it.
type Done<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// What the hooks need, with the app's state type erased until `on_answers` names it.
struct Setup {
    key: String,
    questions: Rc<[Question]>,
    access: Rc<dyn Any>,
    submit: Option<Rc<dyn Any>>,
    dismiss: Option<Rc<dyn Any>>,
}

/// The app's state type, known: what a key or a press does to it.
struct Run<S> {
    key: String,
    questions: Rc<[Question]>,
    access: Access<S>,
    submit: Option<Done<S>>,
    dismiss: Option<Done<S>>,
}

impl<S: 'static> Run<S> {
    /// Applies `action` to the answers and does what it asks of the app: the caret into the
    /// field, back out of it, the reply, the dismissal; the highlighted row comes into sight.
    fn act(&self, s: &mut S, tx: &mut Tx, action: Action) {
        let before = (self.access)(s).at();
        let outcome = (self.access)(s).apply(&self.questions, action);
        let answers = (self.access)(s);
        let (at, focus) = (answers.at(), answers.focus());
        if let (Some(question), Some(focus)) = (self.questions.get(at), focus) {
            let row = if keys::has_custom(question) && focus == question.options.len() { "custom".to_owned() } else { format!("option-{focus}") };
            tx.scroll_into_view_in(part(&self.key, "scroll"), part(&self.key, &row));
        }
        match outcome {
            Outcome::Stay if at != before => tx.focus(options_key(&self.key), tx.focus_visible()),
            Outcome::Stay => {}
            Outcome::Typing => tx.focus(part(&self.key, "custom-field"), tx.focus_visible()),
            Outcome::Leave => tx.focus(options_key(&self.key), true),
            Outcome::Submit => {
                if let Some(f) = &self.submit {
                    f(s, tx);
                }
            }
            Outcome::Dismiss => {
                if let Some(f) = &self.dismiss {
                    f(s, tx);
                }
            }
        }
    }
}

/// The hooks the face attaches to its parts, over the app's state type.
struct Wire {
    /// The face: Escape and the primary modifier with Enter from anywhere in it, and focus on
    /// the options as it appears.
    root: Box<dyn Fn(El) -> El>,
    /// The options group: the table's keys.
    group: Box<dyn Fn(El) -> El>,
    /// A row or chip pressed.
    press: Box<dyn Fn(El, Action) -> El>,
    /// The custom row pressed: the highlight moves to it and the caret goes into its field.
    open_custom: Box<dyn Fn(El, usize) -> El>,
    /// The field of question `q`.
    field: Box<dyn Fn(TextArea, usize) -> TextArea>,
    /// A footer button pressed.
    button: Box<dyn Fn(Button, Action) -> Button>,
}

fn make_wire<S: 'static>(setup: &Setup) -> Option<Wire> {
    let access = setup.access.clone().downcast::<Access<S>>().ok()?;
    let done = |any: &Option<Rc<dyn Any>>| any.clone().and_then(|f| f.downcast::<Done<S>>().ok()).map(|f| Rc::clone(&*f));
    debug_assert!(setup.submit.is_none() == done(&setup.submit).is_none(), "on_answers and on_submit take one state type");
    debug_assert!(setup.dismiss.is_none() == done(&setup.dismiss).is_none(), "on_answers and on_dismiss take one state type");
    let run = Rc::new(Run {
        key: setup.key.clone(),
        questions: Rc::clone(&setup.questions),
        access: Rc::clone(&*access),
        submit: done(&setup.submit),
        dismiss: done(&setup.dismiss),
    });
    let options = options_key(&run.key);

    let root = {
        let (run, options) = (Rc::clone(&run), options.clone());
        Box::new(move |face: El| {
            let run = Rc::clone(&run);
            let options = options.clone();
            face.on_mount(move |_: &mut S, tx: &mut Tx| tx.focus_when_shown(options.clone(), false)).on_key(
                move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    // From the footer's buttons only the keys no button owns.
                    match keys::route((run.access)(s), &run.questions, ev) {
                        Some(action @ (Action::Dismiss | Action::Next)) if !tx.key_repeat() => {
                            run.act(s, tx, action);
                            true
                        }
                        _ => false,
                    }
                },
            )
        }) as Box<dyn Fn(El) -> El>
    };
    let group = {
        let run = Rc::clone(&run);
        Box::new(move |options: El| {
            let run = Rc::clone(&run);
            options.on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                let Some(action) = keys::route((run.access)(s), &run.questions, ev) else { return false };
                // A held key acts once: Enter goes on, a digit picks, and a repeat of either is the key's.
                if !tx.key_repeat() || matches!(action, Action::Move(_) | Action::Go(_)) {
                    run.act(s, tx, action);
                }
                true
            })
        }) as Box<dyn Fn(El) -> El>
    };
    let press = {
        let run = Rc::clone(&run);
        Box::new(move |e: El, action: Action| {
            let run = Rc::clone(&run);
            e.on_press(move |s: &mut S, tx: &mut Tx| run.act(s, tx, action.clone()))
        }) as Box<dyn Fn(El, Action) -> El>
    };
    let open_custom = {
        let run = Rc::clone(&run);
        Box::new(move |e: El, row: usize| {
            let run = Rc::clone(&run);
            e.on_press(move |s: &mut S, tx: &mut Tx| {
                run.act(s, tx, Action::Move(row));
                tx.focus(part(&run.key, "custom-field"), tx.focus_visible());
            })
        }) as Box<dyn Fn(El, usize) -> El>
    };
    let field = {
        let run = Rc::clone(&run);
        Box::new(move |area: TextArea, q: usize| {
            let (r_edit, r_change, r_submit, r_key, r_focus) = (Rc::clone(&run), Rc::clone(&run), Rc::clone(&run), Rc::clone(&run), Rc::clone(&run));
            area.on_edit(rune::edit_access(move |s: &mut S| (r_edit.access)(s).draft_mut(q)))
                .on_change(move |s: &mut S, _: &mut Tx| (r_change.access)(s).typed(&r_change.questions, q))
                .on_submit(move |s: &mut S, tx: &mut Tx| {
                    if !tx.key_repeat() {
                        r_submit.act(s, tx, Action::Next);
                    }
                })
                .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                    let answers = (r_key.access)(s);
                    let at_start = answers.caret_at_start(q);
                    let Some(action) = keys::field_key(answers, &r_key.questions, ev, at_start) else { return false };
                    if tx.key_repeat() && !matches!(action, Action::Move(_)) {
                        return true;
                    }
                    let back = matches!(action, Action::Leave | Action::Move(_));
                    r_key.act(s, tx, action);
                    if back {
                        tx.focus(options_key(&r_key.key), true);
                    }
                    true
                })
                .on_focus_change(move |s: &mut S, focused: bool, tx: &mut Tx| {
                    if focused && let Some(question) = r_focus.questions.get(q) {
                        r_focus.act(s, tx, Action::Move(question.options.len()));
                    }
                })
        }) as Box<dyn Fn(TextArea, usize) -> TextArea>
    };
    let button = {
        let run = Rc::clone(&run);
        Box::new(move |b: Button, action: Action| {
            let run = Rc::clone(&run);
            b.on_press(move |s: &mut S, tx: &mut Tx| run.act(s, tx, action.clone()))
        }) as Box<dyn Fn(Button, Action) -> Button>
    };
    Some(Wire { root, group, press, open_custom, field, button })
}

/// `QuestionDock::new("ask", &questions, &answers).on_answers(..).on_submit(..).build(t)`.
pub struct QuestionDock {
    key: String,
    questions: Rc<[Question]>,
    answers: Answers,
    access: Option<Rc<dyn Any>>,
    submit: Option<Rc<dyn Any>>,
    dismiss: Option<Rc<dyn Any>>,
    make: Option<fn(&Setup) -> Option<Wire>>,
}

impl QuestionDock {
    /// A dock keyed `key` that asks `questions`, as `answers` has them so far.
    pub fn new(key: impl Into<String>, questions: &[Question], answers: &Answers) -> Self {
        Self {
            key: key.into(),
            questions: questions.iter().map(cap::question).collect(),
            answers: answers.clone(),
            access: None,
            submit: None,
            dismiss: None,
            make: None,
        }
    }

    /// Where the app keeps its [`Answers`]: every press and key changes them there. Without it
    /// the dock is a picture.
    pub fn on_answers<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut Answers + 'static) -> Self {
        let f: Access<S> = Rc::new(f);
        self.access = Some(Rc::new(f));
        self.make = Some(make_wire::<S>);
        self
    }

    /// The last question is answered (Submit, or Enter, or the primary modifier with Enter on
    /// it): the app sends [`Answers::texts`].
    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f: Done<S> = Rc::new(f);
        self.submit = Some(Rc::new(f));
        self
    }

    /// Escape, or Dismiss: the user turns the questions down.
    pub fn on_dismiss<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f: Done<S> = Rc::new(f);
        self.dismiss = Some(Rc::new(f));
        self
    }

    pub fn build(self, t: Theme) -> El {
        self.build_in(t, rtl())
    }

    /// [`build`](Self::build) for a locale that runs right to left (`rtl`) or not.
    fn build_in(self, t: Theme, rtl: bool) -> El {
        let Self { key, questions, answers, access, submit, dismiss, make } = self;
        let Some(last) = questions.len().checked_sub(1) else { return el().key(key) };
        let at = answers.at().min(last);
        let question = &questions[at];
        let wire =
            access.zip(make).and_then(|(access, make)| make(&Setup { key: key.clone(), questions: Rc::clone(&questions), access, submit, dismiss }));
        let face = Face { t, key: &key, rtl, questions: &questions, answers: &answers, at, question, wire: wire.as_ref() };

        let title = if question.prompt.trim().is_empty() { t!("chat.dock.question.title").to_owned() } else { cap::line(&question.prompt) };
        let content = face.content();
        let content = match &wire {
            Some(w) => (w.root)(content),
            None => content,
        };
        DockFrame::new(key, title).child(content).build(t)
    }
}

/// What one build of the face reads.
struct Face<'a> {
    t: Theme<'a>,
    key: &'a str,
    rtl: bool,
    questions: &'a [Question],
    answers: &'a Answers,
    at: usize,
    question: &'a Question,
    wire: Option<&'a Wire>,
}

impl Face<'_> {
    fn part(&self, name: &str) -> String {
        part(self.key, name)
    }

    /// The prompt, the options and the footer.
    fn content(&self) -> El {
        let t = self.t;
        let mut head = col().key(self.part("head")).w_full().px(PAD).pt(PAD).gap(HEAD_GAP);
        head = head.child(t.typeset(TextRole::Strong, self.question.prompt.clone()).key(self.part("prompt")).wrap().selectable(true));
        // "Pick any" and the app's hint share the one line: `Pick any · <hint>`.
        let hint = self.question.hint.as_deref().map(str::trim).filter(|h| !h.is_empty());
        let line = match (self.question.many, hint) {
            (true, Some(hint)) => Some(format!("{} · {hint}", t!("chat.dock.question.many"))),
            (true, None) => Some(t!("chat.dock.question.many").to_owned()),
            (false, hint) => hint.map(str::to_owned),
        };
        if let Some(line) = line {
            head = head.child(t.typeset(TextRole::Meta, line).key(self.part("hint")).wrap());
        }
        let viewport = col().w_full().shrink().min_h(0.0).px(PAD - LIST_PAD).py(PAD - LIST_PAD);
        let scroll = scroller(self.part("scroll")).bar(Bar::ScrollView).build::<()>(t.p, viewport, self.options());
        col().key(self.part("face")).w_full().shrink().min_h(0.0).child(head).child(scroll).child(self.footer())
    }

    /// The row the keys are on, none until the user has chosen one.
    fn highlighted(&self) -> Option<usize> {
        self.answers.focus().map(|row| row.min(keys::rows(self.question) - 1))
    }

    fn row_key(&self, row: usize) -> String {
        if keys::has_custom(self.question) && row == self.question.options.len() { self.part("custom") } else { self.part(&format!("option-{row}")) }
    }

    fn options(&self) -> El {
        let (q, question) = (self.at, self.question);
        let role = if question.many { "group" } else { "radiogroup" };
        let mut group = col()
            .key(options_key(self.key))
            .w_full()
            .gap(LIST_GAP)
            .px(LIST_PAD)
            .py(LIST_PAD)
            .role(role)
            .label(cap::line(&question.prompt))
            .focusable(true)
            .no_focus_ring();
        if let Some(row) = self.highlighted() {
            group = group.active_descendant(self.row_key(row));
        }
        for (i, choice) in question.options.iter().enumerate() {
            let words =
                [Some((TextRole::Row, choice.label.clone(), "label")), choice.description.clone().map(|d| (TextRole::Description, d, "description"))];
            let body = self.words(&format!("option-{i}"), words);
            let name = format!("option-{i}");
            let picked = self.answers.is_picked(q, i);
            let chip = self.chip(&name, i, picked);
            let mut frame = self.frame(&name, i, picked, chip, body, &choice.label, choice.description.as_deref());
            if let Some(w) = self.wire {
                frame = (w.press)(frame, Action::Pick(i));
            }
            group = group.child(frame);
        }
        if keys::has_custom(question) {
            group = group.child(self.custom_row());
        }
        match self.wire {
            Some(w) => (w.group)(group),
            None => group,
        }
    }

    /// The label and description of a row, one over the other.
    fn words<const N: usize>(&self, name: &str, lines: [Option<(TextRole, String, &str)>; N]) -> El {
        let mut words = col().key(self.part(&format!("{name}-words"))).grow(1.0).shrink().min_w(0.0).gap(WORDS_GAP).a11y_hidden();
        for (role, text, id) in lines.into_iter().flatten() {
            words = words.child(self.t.typeset(role, text).key(self.part(&format!("{name}-{id}"))).wrap());
        }
        words
    }

    /// A row's number mark: the digit of the key that picks it (none past the ninth), in a chip
    /// that takes the accent once picked.
    fn chip(&self, name: &str, place: usize, picked: bool) -> El {
        let t = self.t;
        let (neutral, accent) = (t.tone(Tone::Neutral), t.tone(Tone::Accent));
        let (fill, ink) = if picked { (accent.bg, accent.fg) } else { (neutral.bg, neutral.fg) };
        let chip = el().key(self.part(&format!("{name}-chip"))).size(MARK_SIDE, MARK_SIDE).radius(RADIUS.sm).center().fill(fill).a11y_hidden();
        if place >= 9 {
            return chip;
        }
        let mark = t.typeset(TextRole::Meta, (place + 1).to_string()).key(self.part(&format!("{name}-mark"))).color(ink);
        chip.child(mark)
    }

    /// A row's frame: its number `chip`, `body`, a check, a wash when picked and the highlight.
    /// `name` keys its parts; `place` is its place among the question's rows.
    #[allow(clippy::too_many_arguments)]
    fn frame(&self, name: &str, place: usize, picked: bool, chip: El, body: El, label: &str, description: Option<&str>) -> El {
        let t = self.t;
        let c = &t.k.c;
        let accent = t.tone(Tone::Accent);
        let fill = if t.dark() { c.layer_01 } else { c.bg_base };
        let part = |p: &str| self.part(&format!("{name}-{p}"));
        let lit = self.highlighted() == Some(place);
        let edge = if picked { accent.border } else { t.border_muted() };
        let cover = |key: String, color| el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(RADIUS.lg).fill(color).a11y_hidden();
        let wash = cover(part("wash"), accent.bg).opacity(if picked { 1.0 } else { 0.0 });
        let cursor = cover(part("cursor"), c.hover).opacity(if lit { 1.0 } else { 0.0 });

        let check = icon(&icons::CHECK_SMALL, CHECK_SIDE).key(part("check")).color(accent.fg).opacity(if picked { 1.0 } else { 0.0 }).a11y_hidden();
        let role = if self.question.many { "checkbox" } else { "radio" };
        let mut e = row()
            .key(self.part(name))
            .role(role)
            .label(label.to_owned())
            .checked(picked)
            .w_full()
            .min_w(0.0)
            .px(ROW_PX)
            .py(ROW_PY)
            .gap(ROW_GAP)
            .items_start()
            .radius(RADIUS.lg)
            .fill(fill)
            .border(t.hair, edge)
            .border_layout()
            .focusable(false)
            .dir(flow(self.rtl))
            .child(wash)
            .child(cursor)
            .child(chip)
            .child(body)
            .child(check);
        if let Some(d) = description {
            e = e.description(cap::line(d));
        }
        if picked { t.elevate(e, Elevation::Raised) } else { e }
    }

    /// "Type your own answer": its number mark, its label over the text field.
    fn custom_row(&self) -> El {
        let (t, q, question) = (self.t, self.at, self.question);
        let row_at = question.options.len();
        let on = self.answers.custom_on(q);
        let draft = self.answers.draft(q);
        let pad = t.k.metrics.text_area.unwrap_or_else(|| TextAreaMetrics::kit(t.k)).padding;
        let mut area = TextArea::new(&draft)
            .plain()
            .width(None)
            .auto_grow(1, FIELD_MAX_ROWS)
            .max_height(FIELD_MAX_H - 2.0 * pad)
            .scroll_bar(true)
            .placeholder(t!("chat.dock.question.custom_placeholder"));
        if let Some(w) = self.wire {
            area = (w.field)(area, q);
        }
        let field = area.build(t.k).key(self.part("custom-field"));
        let label = t.typeset(TextRole::Row, t!("chat.dock.question.custom")).key(self.part("custom-label")).color(t.muted()).a11y_hidden();
        let body = col().key(self.part("custom-words")).grow(1.0).shrink().min_w(0.0).child(label).child(field);
        // The chip toggles the answer; the rest of the row opens its field.
        let mut chip = self.chip("custom", row_at, on);
        if let Some(w) = self.wire {
            chip = (w.press)(chip, Action::Pick(row_at));
        }
        let mut frame = self.frame("custom", row_at, on, chip, body, t!("chat.dock.question.custom"), None);
        if let Some(w) = self.wire {
            frame = (w.open_custom)(frame, row_at);
        }
        frame
    }

    fn footer(&self) -> El {
        let (t, at, n) = (self.t, self.at, self.questions.len());
        let c = &t.k.c;
        let can = self.wire.is_some() && keys::can_submit(self.answers, self.questions);
        let button = |key: &str, label: &str, variant: ButtonVariant, action: Option<Action>, enabled: bool| {
            let b = Button::new(label).variant(variant).disabled(!enabled);
            let b = match (&self.wire, action) {
                (Some(w), Some(action)) if enabled => (w.button)(b, action),
                _ => b,
            };
            // Enter presses a focused button, as Space does.
            b.build(t.k).key(self.part(key)).press_on_return()
        };
        let dismiss = button("dismiss", t!("chat.dock.question.dismiss"), ButtonVariant::GhostMuted, Some(Action::Dismiss), self.wire.is_some());
        let mut trailing = Vec::new();
        if n > 1 {
            let position = t!("chat.dock.question.position", n = at + 1, total = n);
            trailing.push(t.typeset(TextRole::Meta, position).key(self.part("position")).color(t.muted()));
        }
        if at > 0 {
            trailing.push(button("back", t!("chat.dock.question.back"), ButtonVariant::Neutral, Some(Action::Go(at - 1)), self.wire.is_some()));
        }
        trailing.push(if at + 1 < n {
            button("next", t!("chat.dock.question.next"), ButtonVariant::Submit, Some(Action::Next), can)
        } else {
            button("submit", t!("chat.dock.question.submit"), ButtonVariant::Submit, Some(Action::Next), can)
        });
        let room = el().key(self.part("room")).grow(1.0).min_w(0.0);
        let tray = if t.dark() { c.layer_02 } else { c.layer_01 };
        row()
            .key(self.part("footer"))
            .w_full()
            .px(FOOTER_PX)
            .py(FOOTER_PY)
            .gap(FOOTER_GAP)
            .center_y()
            .fill(tray)
            .border_sides([0.0, t.hair, 0.0, 0.0], t.border_muted())
            .border_layout()
            .children(footer_order(self.rtl, vec![dismiss], room, trailing))
    }
}

#[cfg(test)]
mod tests;
