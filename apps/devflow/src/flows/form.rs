//! The new-flow form (S7): the kind of request (feature, bug, goal), a title, a description, the
//! project folder and the base branch, then Start. What is typed is checked here ([`NewForm::submit`]);
//! the folder and its base branch are checked by the worker that makes the flow, whose answer
//! comes back as an error under the field it belongs to.
//!
//! Keys: `devflow-new` (`-kind`, `-title`, `-description`, `-project`, `-base`, `-start`,
//! `-cancel`, `-find`, `-error`; each field in a `-<name>-field` group).

use std::path::Path;

use rune::{El, TextEdit, Tx, col, row, text_input};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonGroup, ButtonVariant, GroupItem};
use sleipnir_ui::forms::FormField;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::style::UI;

use super::apply::Field;
use super::{Action, Flows, Request, Screen};
use crate::flow::triage::Kind;
use crate::state::STATE;
use crate::t;

/// What is wrong with each field, if anything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Errors {
    pub title: Option<String>,
    pub description: Option<String>,
    pub project: Option<String>,
    pub base: Option<String>,
    /// Not about one field: the form's foot says it.
    pub form: Option<String>,
}

/// The form's fields as typed.
#[derive(Default)]
pub struct NewForm {
    pub kind: Kind,
    pub title: TextEdit,
    pub description: TextEdit,
    pub project: TextEdit,
    pub base: TextEdit,
    pub errors: Errors,
    /// The flow is being made: Start waits.
    pub busy: bool,
}

impl NewForm {
    /// Checks what was typed. A request when it is fine (and the form waits for the worker), else
    /// the errors are set.
    pub fn submit(&mut self) -> Option<Request> {
        if self.busy {
            return None;
        }
        let project = self.project.text.trim().to_owned();
        self.errors = Errors {
            title: self.title.text.trim().is_empty().then(|| t!("new.error.title").to_owned()),
            description: self.description.text.trim().is_empty().then(|| t!("new.error.description").to_owned()),
            project: if project.is_empty() {
                Some(t!("new.error.project").to_owned())
            } else {
                (!Path::new(&project).is_absolute()).then(|| t!("new.error.relative").to_owned())
            },
            ..Errors::default()
        };
        let e = &self.errors;
        if e.title.is_some() || e.description.is_some() || e.project.is_some() {
            return None;
        }
        self.busy = true;
        let base = self.base.text.trim();
        Some(Request {
            kind: self.kind,
            title: self.title.text.trim().to_owned(),
            description: self.description.text.clone(),
            project: project.into(),
            base: (!base.is_empty()).then(|| base.to_owned()),
        })
    }

    /// The worker could not make the flow: `message` goes under `field`.
    pub fn failed(&mut self, field: Field, message: String) {
        self.busy = false;
        match field {
            Field::Project => self.errors.project = Some(message),
            Field::Base => self.errors.base = Some(message),
            Field::Form => self.errors.form = Some(message),
        }
    }

    /// Empties the form: a flow was made from it.
    pub fn reset(&mut self) {
        *self = NewForm { kind: self.kind, ..NewForm::default() };
    }
}

fn flows(s: &mut App) -> &mut Flows {
    &mut s.kernel.slots.get_mut(&STATE).flows
}

macro_rules! field_of {
    ($name:ident, $field:ident) => {
        fn $name(s: &mut App) -> &mut TextEdit {
            &mut flows(s).form.$field
        }
    };
}

field_of!(title_of, title);
field_of!(description_of, description);
field_of!(project_of, project);
field_of!(base_of, base);

/// Start: asks the live side to make the flow, if what is typed checks out.
fn start(s: &mut App, _: &mut Tx) {
    let flows = flows(s);
    if let Some(request) = flows.form.submit() {
        flows.actions.push(Action::Create(request));
    }
}

/// Find flows in the typed project folder.
fn find(s: &mut App, _: &mut Tx) {
    let flows = flows(s);
    let project = flows.form.project.text.trim().to_owned();
    flows.form.errors.project = None;
    if project.is_empty() || !Path::new(&project).is_absolute() {
        flows.form.errors.project = Some(t!("new.error.project").to_owned());
        return;
    }
    flows.actions.push(Action::Find(project.into()));
    flows.screen = Screen::List;
}

fn cancel(s: &mut App, _: &mut Tx) {
    flows(s).screen = Screen::List;
}

/// A one-line (or, for the description, several-line) text field.
fn input(t: Theme, key: &str, label: &str, placeholder: &str, edit: &TextEdit, field: fn(&mut App) -> &mut TextEdit, lines: bool) -> El {
    let input = text_input(edit, UI)
        .key(key.to_owned())
        .label(label.to_owned())
        .placeholder(placeholder.to_owned(), t.p.muted)
        .w_full()
        .py(8.0)
        .px(10.0)
        .radius(6.0)
        .fill(t.p.bg_base)
        .border(1.0, t.p.border_muted)
        .on_edit(field);
    if lines { input.min_h(96.0) } else { input.single_line() }
}

/// A field with its label above and its help or error below.
fn labelled(t: Theme, name: &str, label: &str, help: Option<&str>, error: &Option<String>, control: El) -> El {
    let mut field = FormField::new(label).error(error.as_deref()).control(control);
    if let Some(help) = help {
        field = field.help(help);
    }
    field.build(t).key(format!("devflow-new-{name}-field"))
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Feature => t!("new.kind.feature"),
        Kind::Bug => t!("new.kind.bug"),
        Kind::Goal => t!("new.kind.goal"),
    }
}

/// The form.
pub fn view(t: Theme, form: &NewForm) -> El {
    let kinds = Kind::ALL.map(|kind| {
        GroupItem::new(kind_label(kind)).key(format!("devflow-new-kind-{}", kind.as_str())).selected(form.kind == kind).on_press(
            move |s: &mut App, _: &mut Tx| {
                flows(s).form.kind = kind;
            },
        )
    });
    let kind = ButtonGroup::new(t!("new.kind")).items(kinds).build(t).key("devflow-new-kind");
    let e = &form.errors;
    let start_button = Button::new(if form.busy { t!("new.busy") } else { t!("new.start") })
        .variant(ButtonVariant::Submit)
        .disabled(form.busy)
        .on_press(start)
        .build(t.k)
        .key("devflow-new-start");
    let buttons = row()
        .key("devflow-new-actions")
        .gap(SPACE.sm)
        .child(start_button)
        .child(Button::new(t!("new.find")).variant(ButtonVariant::Neutral).on_press(find).build(t.k).key("devflow-new-find"))
        .child(Button::new(t!("new.cancel")).variant(ButtonVariant::Neutral).on_press(cancel).build(t.k).key("devflow-new-cancel"));
    let foot = e.form.as_ref().map(|message| {
        t.typeset(TextRole::Description, message.clone()).key("devflow-new-error").color(t.tone(sleipnir_ui::foundations::Tone::Danger).fg).wrap()
    });
    col()
        .key("devflow-new")
        .w_full()
        .max_w(640.0)
        .px(SPACE.xl)
        .py(SPACE.xl)
        .gap(SPACE.lg)
        .child(t.typeset(TextRole::Title, t!("new.title")).key("devflow-new-title-text"))
        .child(labelled(t, "kind", t!("new.kind"), None, &None, kind))
        .child(labelled(
            t,
            "title",
            t!("new.field.title"),
            None,
            &e.title,
            input(t, "devflow-new-title", t!("new.field.title"), t!("new.field.title.hint"), &form.title, title_of, false),
        ))
        .child(labelled(
            t,
            "description",
            t!("new.field.description"),
            Some(t!("new.field.description.help")),
            &e.description,
            input(
                t,
                "devflow-new-description",
                t!("new.field.description"),
                t!("new.field.description.hint"),
                &form.description,
                description_of,
                true,
            ),
        ))
        .child(labelled(
            t,
            "project",
            t!("new.field.project"),
            None,
            &e.project,
            input(t, "devflow-new-project", t!("new.field.project"), t!("new.field.project.hint"), &form.project, project_of, false),
        ))
        .child(labelled(
            t,
            "base",
            t!("new.field.base"),
            Some(t!("new.field.base.help")),
            &e.base,
            input(t, "devflow-new-base", t!("new.field.base"), t!("new.field.base.hint"), &form.base, base_of, false),
        ))
        .children(foot)
        .child(buttons)
}
