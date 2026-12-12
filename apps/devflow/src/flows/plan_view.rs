//! The flow view's Spec and Tickets tabs (S9), drawn from what planning wrote: `spec.md` as prose,
//! and the tickets as a list with their edges ("Blocked by 01, 02", "Blocks 04"), a warning on a
//! cycle, on a Blocked-by item that matches no ticket, on two tickets with one number and on a
//! file in `issues/` that is not a ticket. The ticket quiz itself happens in the planning session,
//! through its forms (S8).
//!
//! Keys: `devflow-spec` (the scroller; `-prose`, `-empty`) and `devflow-tickets` (the scroller;
//! `-list`, `-cycle-<i>`, `-duplicate-<n>`, `-unreadable`, `-empty`, and per ticket `-<NN>`
//! (`-<NN>-<file stem>` when two tickets share the number) with `-number`, `-title`, `-status`, `-blocked`, `-blocks`, `-unmatched`, `-what`, `-criteria`).

use rune::{El, col, row};
use sleipnir_shell::App;
use sleipnir_ui::content::Prose;
use sleipnir_ui::elements::Tag;
use sleipnir_ui::feedback::alert::Alert;
use sleipnir_ui::feedback::empty::EmptyState;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::scroller::{Bar, scroller};

use crate::flow::tickets::{Blockers, Ticket, Tickets};
use crate::t;

/// The spec's text column.
const SPEC_W: f32 = 720.0;

/// The status a merged ticket's file gets (S10).
const DONE: &str = "done";

/// `NN`, as the files number tickets.
fn number(n: u32) -> String {
    format!("{n:02}")
}

/// `01, 02`.
fn numbers(list: &[u32]) -> String {
    list.iter().map(|n| number(*n)).collect::<Vec<_>>().join(", ")
}

/// A tab's content, scrolling under the tabs.
fn scrolled(t: Theme, key: &str, content: El) -> El {
    scroller(key).bar(Bar::Native).build::<App>(t.p, col().w_full().grow(1.0).min_h(0.0), content)
}

/// The Spec tab: `spec.md` as prose, or a note that there is none yet.
pub fn spec(t: Theme, spec: Option<&str>) -> El {
    let content = match spec {
        Some(text) => col().w_full().px(SPACE.lg).pb(SPACE.lg).child(Prose::new("devflow-spec-prose", text).width(SPEC_W).build(t)),
        None => col().w_full().child(EmptyState::new("devflow-spec-empty", &icons::FILE_DOCUMENT, t!("plan.spec.none")).build(t)),
    };
    scrolled(t, "devflow-spec", content)
}

/// The Tickets tab: the warnings, then every ticket with its edges.
pub fn tickets(t: Theme, set: &Tickets) -> El {
    let mut list = col().key("devflow-tickets-list").w_full().px(SPACE.lg).pb(SPACE.lg).gap(SPACE.sm);
    for (i, cycle) in set.cycles.iter().enumerate() {
        let path = cycle.iter().chain(cycle.first()).map(|n| number(*n)).collect::<Vec<_>>().join(" → ");
        let alert = Alert::new(format!("devflow-tickets-cycle-{i}"), t!("plan.tickets.cycle", path = path))
            .tone(Tone::Warning)
            .detail(t!("plan.tickets.cycle.detail"))
            .build(t);
        list = list.child(alert);
    }
    for n in &set.duplicates {
        let alert =
            Alert::new(format!("devflow-tickets-duplicate-{n}"), t!("plan.tickets.duplicate", number = number(*n))).tone(Tone::Warning).build(t);
        list = list.child(alert);
    }
    if !set.unreadable.is_empty() {
        let alert = Alert::new("devflow-tickets-unreadable", t!("plan.tickets.unreadable", files = set.unreadable.join(", ")))
            .tone(Tone::Warning)
            .detail(t!("plan.tickets.unreadable.detail"))
            .build(t);
        list = list.child(alert);
    }
    if set.list.is_empty() {
        list = list.child(EmptyState::new("devflow-tickets-empty", &icons::CHECKLIST, t!("plan.tickets.none")).build(t));
    }
    for (ticket, blockers) in set.list.iter().zip(&set.blockers) {
        // Two tickets may share a number (warned of above): their file names keep the keys apart.
        let key = match set.duplicates.contains(&ticket.number) {
            true => format!("devflow-tickets-{}-{}", number(ticket.number), ticket.file.trim_end_matches(".md")),
            false => format!("devflow-tickets-{}", number(ticket.number)),
        };
        list = list.child(card(t, key, ticket, blockers, &set.blocks(ticket.number)));
    }
    scrolled(t, "devflow-tickets", list)
}

/// What a ticket's unmatched items say.
fn unmatched(items: &[String]) -> String {
    let quoted = items.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(", ");
    if items.len() == 1 { t!("plan.tickets.unmatched.one", items = quoted) } else { t!("plan.tickets.unmatched.many", items = quoted) }
}

/// One ticket: its number, title and status, its edges, what it builds and its criteria.
fn card(t: Theme, key: String, ticket: &Ticket, blockers: &Blockers, blocks: &[u32]) -> El {
    let done = ticket.status.trim().eq_ignore_ascii_case(DONE);
    let mut head = row()
        .w_full()
        .gap(SPACE.sm)
        .center_y()
        .child(t.typeset(TextRole::Meta, number(ticket.number)).key(format!("{key}-number")).color(t.faint()))
        .child(t.typeset(TextRole::Row, ticket.title.clone()).key(format!("{key}-title")).grow(1.0).min_w(0.0).wrap());
    if !ticket.status.trim().is_empty() {
        let tone = if done { Tone::Success } else { Tone::Neutral };
        head = head.child(Tag::new(ticket.status.trim().to_owned()).tone(tone).build(t).key(format!("{key}-status")));
    }
    let blocked = if blockers.tickets.is_empty() {
        (blockers.unmatched.is_empty()).then(|| t!("plan.tickets.no_blockers").to_owned())
    } else {
        Some(t!("plan.tickets.blocked_by", numbers = numbers(&blockers.tickets)))
    };
    let mut edges = row().w_full().gap(SPACE.md);
    if let Some(text) = blocked {
        edges = edges.child(t.typeset(TextRole::Description, text).key(format!("{key}-blocked")).color(t.muted()));
    }
    if !blocks.is_empty() {
        edges = edges.child(
            t.typeset(TextRole::Description, t!("plan.tickets.blocks", numbers = numbers(blocks))).key(format!("{key}-blocks")).color(t.muted()),
        );
    }
    let mut card = col()
        .key(key.clone())
        .w_full()
        .px(SPACE.md)
        .py(SPACE.md)
        .gap(SPACE.xs)
        .radius(8.0)
        .fill(t.p.layer1)
        .border(1.0, t.p.border_muted)
        .child(head)
        .child(edges);
    if !blockers.unmatched.is_empty() {
        let ink = t.tone(Tone::Warning).fg;
        card = card.child(t.typeset(TextRole::Description, unmatched(&blockers.unmatched)).key(format!("{key}-unmatched")).color(ink).wrap());
    }
    if !ticket.what.is_empty() {
        card = card.child(t.typeset(TextRole::Description, ticket.what.clone()).key(format!("{key}-what")).color(t.text()).wrap());
    }
    if !ticket.criteria.is_empty() {
        let met = ticket.criteria.iter().filter(|c| c.done).count();
        let text = t!("plan.tickets.criteria", met = met, total = ticket.criteria.len());
        card = card.child(t.typeset(TextRole::Meta, text).key(format!("{key}-criteria")).color(t.faint()));
    }
    card
}
