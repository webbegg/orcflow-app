//! One flow (S7): its name and folder, where it stands (researching, planning, "Waiting on you:
//! `<reason>`" with Retry, "Paused: needs `<phase>`", "Ready to build", "Ready to diagnose", or
//! read only, "continue in a plain session"), and its session: the session view's own parts, so the
//! question dock and the answered rows of S8 are the same ones.
//!
//! At the route approval (a form while `FLOW.md` says `Status: routing` and its Route table has
//! rows) the route table and its label show beside the dock.
//!
//! Keys: `devflow-flow` with `-head` (`-back`, `-title`, `-folder`), `-status` (`-state`, `-hint`,
//! `-retry`), `-body`, `-session` (the session parts), `-route` (`-title`, `-label`, `-<n>`) and
//! `-open-session`.

use rune::{El, Tx, col, row};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, Tag};
use sleipnir_ui::feedback::empty::EmptyState;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;

use super::{Key, Line, Screen, current, flow_of, line};
use crate::flow::doc::{FlowDoc, RouteRow};
use crate::flow::triage::{self, Label};
use crate::session::hub::Action;
use crate::session::view::parts;
use crate::state::STATE;
use crate::t;

/// The width of the route table beside the dock.
const ROUTE_W: f32 = 340.0;

/// The label as the route table says it.
pub fn label_text(label: Label) -> &'static str {
    match label {
        Label::Bug => t!("flow.label.bug"),
        Label::Foggy => t!("flow.label.foggy"),
        Label::Gaps => t!("flow.label.gaps"),
        Label::Clear => t!("flow.label.clear"),
    }
}

/// The flow `key`.
pub fn view(t: Theme, s: &App, key: &Key, reduced: bool) -> El {
    let st = s.kernel.slots.get(&STATE);
    let record = flow_of(&st.sessions.saved, key);
    let doc = st.flows.docs.get(key);
    let line = line(record, doc);
    let session = record.and_then(current).map(|c| c.id.clone());
    let body = body(t, s, doc, session.as_deref(), reduced);
    col().key("devflow-flow").w_full().grow(1.0).shrink().child(head(t, key)).child(status(t, &line, session.as_deref())).child(body)
}

fn back(s: &mut App, _: &mut Tx) {
    s.kernel.slots.get_mut(&STATE).flows.screen = Screen::List;
}

fn head(t: Theme, key: &Key) -> El {
    let folder = key.0.display().to_string();
    let back = Button::new(t!("flow.back")).variant(ButtonVariant::Neutral).on_press(back).build(t.k).key("devflow-flow-back");
    row()
        .key("devflow-flow-head")
        .w_full()
        .px(SPACE.lg)
        .py(SPACE.md)
        .gap(SPACE.md)
        .center_y()
        .child(back)
        .child(t.typeset(TextRole::Title, key.1.clone()).key("devflow-flow-title"))
        .child(t.typeset(TextRole::Description, folder).key("devflow-flow-folder").color(t.faint()).grow(1.0))
}

/// Retry (D26) on the flow's session: it is prompted again, or started again if it is gone.
fn retry(session: String) -> impl Fn(&mut App, &mut Tx) + 'static {
    move |s: &mut App, _: &mut Tx| {
        let st = s.kernel.slots.get_mut(&STATE);
        st.sessions.actions.push(Action::Retry { session: session.clone() });
    }
}

fn status(t: Theme, line: &Line, session: Option<&str>) -> El {
    let tone = match line {
        Line::Waiting(_) => Tone::Warning,
        Line::Build | Line::Diagnose | Line::Done => Tone::Success,
        _ => Tone::Neutral,
    };
    let ink = t.tone(tone).fg;
    let retry = match (line, session) {
        (Line::Waiting(_), Some(session)) => Some(
            Button::new(t!("flow.retry")).variant(ButtonVariant::Neutral).on_press(retry(session.to_owned())).build(t.k).key("devflow-flow-retry"),
        ),
        _ => None,
    };
    let hint = line.hint().map(|h| t.typeset(TextRole::Description, h).key("devflow-flow-hint").color(t.muted()).wrap());
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(t.typeset(TextRole::Strong, line.text()).key("devflow-flow-state").color(ink).wrap())
        .children(hint);
    row().key("devflow-flow-status").w_full().px(SPACE.lg).pb(SPACE.md).gap(SPACE.md).center_y().child(about).children(retry)
}

/// The route table and its label, as read from `FLOW.md`.
fn route(t: Theme, doc: &FlowDoc) -> El {
    let rows = doc.route();
    let label = triage::route_label(&rows);
    let list = rows.iter().map(|r| route_row(t, r));
    col()
        .key("devflow-flow-route")
        .w(ROUTE_W)
        .shrink()
        .px(SPACE.md)
        .py(SPACE.md)
        .gap(SPACE.sm)
        .radius(8.0)
        .fill(t.p.layer1)
        .border(1.0, t.p.border_muted)
        .child(t.typeset(TextRole::Strong, t!("flow.route.title")).key("devflow-flow-route-title"))
        .child(row().child(Tag::new(t!("flow.route.label", label = label_text(label))).tone(Tone::Accent).build(t).key("devflow-flow-route-label")))
        .children(list)
}

fn route_row(t: Theme, r: &RouteRow) -> El {
    let key = format!("devflow-flow-route-{}", r.number);
    let runs = r.decision.trim().eq_ignore_ascii_case("run");
    let mut name = row().gap(SPACE.sm).center_y().child(
        t.typeset(if runs { TextRole::Row } else { TextRole::Description }, format!("{} {}", r.number, r.phase))
            .key(format!("{key}-phase"))
            .color(if runs { t.text() } else { t.faint() })
            .grow(1.0),
    );
    name = name.child(t.typeset(TextRole::Meta, r.decision.clone()).key(format!("{key}-decision")).color(if runs { t.muted() } else { t.faint() }));
    let mut out = col().key(key.clone()).w_full().gap(1.0).child(name);
    if runs && !r.reason.trim().is_empty() {
        out = out.child(t.typeset(TextRole::Description, r.reason.clone()).key(format!("{key}-reason")).color(t.muted()).wrap());
    }
    out
}

/// "Show the session": the session view's parts draw the session the view has open, so this one
/// is opened first when another is.
fn open_session(session: String) -> impl Fn(&mut App, &mut Tx) + 'static {
    move |s: &mut App, _: &mut Tx| s.kernel.slots.get_mut(&STATE).sessions.open = Some(session.clone())
}

fn body(t: Theme, s: &App, doc: Option<&FlowDoc>, session: Option<&str>, reduced: bool) -> El {
    let st = s.kernel.slots.get(&STATE);
    let ui = session.and_then(|id| st.sessions.list.get(id));
    let Some(ui) = ui else {
        return col()
            .key("devflow-flow-body")
            .w_full()
            .grow(1.0)
            .shrink()
            .child(EmptyState::new("devflow-flow-empty", &icons::FOLDER, t!("flow.no_session")).build(t));
    };
    // The session parts draw the session the session view has open (its rows are built from it).
    if st.sessions.open.as_deref() != Some(ui.id.as_str()) {
        let button = Button::new(t!("flow.open_session"))
            .variant(ButtonVariant::Neutral)
            .on_press(open_session(ui.id.clone()))
            .build(t.k)
            .key("devflow-flow-open-session");
        return col().key("devflow-flow-body").w_full().grow(1.0).shrink().px(SPACE.lg).child(button);
    }
    let approval = doc.filter(|d| triage::is_route_approval(d)).filter(|_| !ui.forms.is_empty());
    let session = col().key("devflow-flow-session").grow(1.0).min_w(0.0).shrink().children(parts(t, s, ui, reduced));
    match approval {
        Some(doc) => row().key("devflow-flow-body").w_full().grow(1.0).shrink().px(SPACE.lg).gap(SPACE.lg).child(route(t, doc)).child(session),
        None => row().key("devflow-flow-body").w_full().grow(1.0).shrink().child(session),
    }
}
