//! Settings › Devflow: the opencode program and the skills folder, a model per role, and which
//! events notify. Rows come from the shell's builders so search can reveal them
//! ([`ROWS`]). A text field's content becomes the setting as it is typed
//! ([`State::sync_from_edits`](crate::state::State::sync_from_edits)); a switch changes it at
//! once. Either way the change is saved only when a data folder is set (a live run).

use rune::{El, TextEdit, text};
use sleipnir_shell::settings::widgets::{page, section, setting, switch, text_field};
use sleipnir_shell::{App, SearchRow};
use sleipnir_ui::palette::Pal;
use sleipnir_ui::style::{CODE, UI};

use crate::config::{DEFAULT_OPENCODE, DEFAULT_SKILLS_DIR, Role};
use crate::state::{STATE, State};
use crate::t;

/// A model row's search entry; its title is the role's.
macro_rules! model_row {
    ($key:literal, $title:literal, $words:literal) => {
        SearchRow { key: $key, title: || t!($title), description: || t!("settings.model.desc"), keywords: $words }
    };
}

/// A notification row's search entry.
macro_rules! notify_row {
    ($key:literal, $title:literal, $desc:literal, $words:literal) => {
        SearchRow { key: $key, title: || t!($title), description: || t!($desc), keywords: $words }
    };
}

/// The page's rows, as search and the palette find them.
pub const ROWS: &[SearchRow] = &[
    SearchRow {
        key: "devflow-opencode-path",
        title: || t!("settings.opencode"),
        description: || t!("settings.opencode.desc"),
        keywords: "opencodePath opencode binary program executable path server",
    },
    SearchRow {
        key: "devflow-skills-dir",
        title: || t!("settings.skills"),
        description: || t!("settings.skills.desc"),
        keywords: "skillsDir skills folder directory marcsh matt pack",
    },
    model_row!("devflow-model-research", "settings.model.research", "model agent llm"),
    model_row!("devflow-model-implementer", "settings.model.implementer", "model agent llm build"),
    model_row!("devflow-model-merger", "settings.model.merger", "model agent llm merge"),
    model_row!("devflow-model-fix", "settings.model.fix", "model agent llm"),
    model_row!("devflow-model-diagnose", "settings.model.diagnose", "model agent llm bug"),
    model_row!("devflow-model-planning", "settings.model.planning", "model agent llm spec tickets"),
    model_row!("devflow-model-code-review", "settings.model.code_review", "model agent llm review"),
    model_row!("devflow-model-retro", "settings.model.retro", "model agent llm retrospective"),
    notify_row!("devflow-notify-waiting-user", "settings.notify.waiting_user", "settings.notify.waiting_user.desc", "notification notify alert"),
    notify_row!("devflow-notify-done", "settings.notify.done", "settings.notify.done.desc", "notification notify finished"),
    notify_row!("devflow-notify-failed", "settings.notify.failed", "settings.notify.failed.desc", "notification notify error"),
];

/// Each role's row key and title, in [`Role::ALL`]'s order.
fn model_row(role: Role) -> (&'static str, &'static str) {
    match role {
        Role::Research => ("devflow-model-research", t!("settings.model.research")),
        Role::Implementer => ("devflow-model-implementer", t!("settings.model.implementer")),
        Role::Merger => ("devflow-model-merger", t!("settings.model.merger")),
        Role::Fix => ("devflow-model-fix", t!("settings.model.fix")),
        Role::Diagnose => ("devflow-model-diagnose", t!("settings.model.diagnose")),
        Role::Planning => ("devflow-model-planning", t!("settings.model.planning")),
        Role::CodeReview => ("devflow-model-code-review", t!("settings.model.code_review")),
        Role::Retro => ("devflow-model-retro", t!("settings.model.retro")),
    }
}

/// Devflow's state, for the row builders' plain-function callbacks.
fn edit_of(s: &mut App) -> &mut State {
    s.kernel.slots.get_mut(&STATE)
}

macro_rules! model_field {
    ($i:literal) => {
        |s: &mut App| -> &mut TextEdit { &mut edit_of(s).edits.models[$i] }
    };
}

/// The model fields, in [`Role::ALL`]'s order: a row builder wants a plain function for each.
const MODEL_FIELDS: [fn(&mut App) -> &mut TextEdit; 8] =
    [model_field!(0), model_field!(1), model_field!(2), model_field!(3), model_field!(4), model_field!(5), model_field!(6), model_field!(7)];

/// Settings › Devflow.
pub fn settings_page(s: &App, p: &Pal, _: &mut Vec<El>) -> El {
    let st = s.kernel.slots.get(&STATE);
    let server = vec![
        setting(
            p,
            "devflow-opencode-path",
            t!("settings.opencode"),
            t!("settings.opencode.desc"),
            text_field(p, "settings-devflow-opencode-path", DEFAULT_OPENCODE, &st.edits.opencode, CODE, |s| &mut edit_of(s).edits.opencode),
        ),
        setting(
            p,
            "devflow-skills-dir",
            t!("settings.skills"),
            t!("settings.skills.desc"),
            text_field(p, "settings-devflow-skills-dir", DEFAULT_SKILLS_DIR, &st.edits.skills, CODE, |s| &mut edit_of(s).edits.skills),
        ),
    ];
    let defaults = crate::config::Settings::default();
    let models = Role::ALL
        .iter()
        .zip(&st.edits.models)
        .zip(MODEL_FIELDS)
        .map(|((&role, edit), field)| {
            let (key, title) = model_row(role);
            let control = text_field(p, &format!("settings-{key}"), defaults.models.get(role), edit, CODE, field);
            setting(p, key, title, t!("settings.model.desc"), control)
        })
        .collect();
    let n = &st.settings.notify;
    let notify = vec![
        setting(
            p,
            "devflow-notify-waiting-user",
            t!("settings.notify.waiting_user"),
            t!("settings.notify.waiting_user.desc"),
            switch(p, "devflow-notify-waiting-user", n.waiting_user, |s| edit_of(s).change(|c| c.notify.waiting_user = !c.notify.waiting_user)),
        ),
        setting(
            p,
            "devflow-notify-done",
            t!("settings.notify.done"),
            t!("settings.notify.done.desc"),
            switch(p, "devflow-notify-done", n.done, |s| edit_of(s).change(|c| c.notify.done = !c.notify.done)),
        ),
        setting(
            p,
            "devflow-notify-failed",
            t!("settings.notify.failed"),
            t!("settings.notify.failed.desc"),
            switch(p, "devflow-notify-failed", n.failed, |s| edit_of(s).change(|c| c.notify.failed = !c.notify.failed)),
        ),
    ];
    let mut body = Vec::new();
    if let Some(error) = &st.settings_error {
        body.push(text(t!("settings.error", error = error)).key("devflow-settings-error").font(UI).color(p.muted).wrap());
    }
    body.push(section(p, "devflow-server", Some(t!("settings.section.server")), server));
    body.push(section(p, "devflow-models", Some(t!("settings.section.models")), models));
    body.push(section(p, "devflow-notify", Some(t!("settings.section.notify")), notify));
    page(p, "settings-devflow", t!("settings.title"), t!("settings.desc"), body)
}
