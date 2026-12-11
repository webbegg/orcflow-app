//! A group's summary from its steps: the main kind first as a lead phrase, then the rest as
//! counts, failures last. "Edited 2 files · 3 reads, 1 command". Pure.
//!
//! Ported from opencode-rune's session-view `activity/label.rs` (MIT, Copyright (c) 2026
//! Anomaly; see `NOTICE`), cut to counts of plain [`Step`]s: opencode's verbs, clauses and
//! "train cars" for its odometer, file names for one or two edits, `used <namespace>` chips,
//! Code Mode scripts and subagent and shell events stay out (D21).

use sleipnir_i18n::t;

use super::rules::{Kind, Step};
use sleipnir_i18n::one_or_other;

/// Between the lead phrase and the counts after it.
pub const LEAD_SEP: &str = " · ";
/// Between one count and the next.
pub const COUNT_SEP: &str = ", ";

/// How many of each kind a group counts, by [`Kind::index`]: an edit or a read as the files it
/// touched, any other step as one ([`Step::counts`]).
pub fn tally(steps: &[Step]) -> [usize; 6] {
    let mut counts = [0; 6];
    for (kind, n) in steps.iter().map(Step::counts) {
        counts[kind.index()] += n;
    }
    counts
}

/// The kind that names the group: the first of [`Kind::LEAD`] the steps count, or `None` for
/// a group with no steps.
pub fn lead(steps: &[Step]) -> Option<Kind> {
    let counts = tally(steps);
    Kind::LEAD.into_iter().find(|kind| counts[kind.index()] > 0)
}

/// How many steps failed.
pub fn failures(steps: &[Step]) -> usize {
    steps.iter().filter(|step| step.failed).count()
}

/// Whether a step is still under way: the label shimmers.
pub fn running(steps: &[Step]) -> bool {
    steps.iter().any(|step| step.running)
}

/// Picks the message for `n` of a kind from one/other keys, filling `{{n}}` (`one_or_other`).
macro_rules! by_kind {
    ($kind:expr, $n:expr, { $($variant:ident => ($one:literal, $other:literal)),+ $(,)? }) => {
        match $kind {
            $(Kind::$variant => one_or_other($n, || t!($one, n = $n), || t!($other, n = $n)),)+
        }
    };
}

/// The lead phrase for `n` of `kind`: "Edited 2 files", "Ran 1 command".
pub fn lead_text(kind: Kind, n: usize) -> String {
    by_kind!(kind, n, {
        Edit => ("chat.activity.lead.edit.one", "chat.activity.lead.edit.other"),
        Read => ("chat.activity.lead.read.one", "chat.activity.lead.read.other"),
        Search => ("chat.activity.lead.search.one", "chat.activity.lead.search.other"),
        Command => ("chat.activity.lead.command.one", "chat.activity.lead.command.other"),
        Web => ("chat.activity.lead.web.one", "chat.activity.lead.web.other"),
        Other => ("chat.activity.lead.other.one", "chat.activity.lead.other.other"),
    })
}

/// The count for `n` of `kind` after the lead: "3 reads", "1 command".
pub fn count_text(kind: Kind, n: usize) -> String {
    by_kind!(kind, n, {
        Edit => ("chat.activity.count.edit.one", "chat.activity.count.edit.other"),
        Read => ("chat.activity.count.read.one", "chat.activity.count.read.other"),
        Search => ("chat.activity.count.search.one", "chat.activity.count.search.other"),
        Command => ("chat.activity.count.command.one", "chat.activity.count.command.other"),
        Web => ("chat.activity.count.web.one", "chat.activity.count.web.other"),
        Other => ("chat.activity.count.other.one", "chat.activity.count.other.other"),
    })
}

/// The group's summary, "Edited 2 files · 3 reads, 1 command": the lead phrase for the main
/// kind, then, after [`LEAD_SEP`], a count of each other kind in [`Kind::ALL`] order and of the
/// failed steps, joined by [`COUNT_SEP`]. Empty for a group with no steps.
pub fn label(steps: &[Step]) -> String {
    let counts = tally(steps);
    let Some(main) = lead(steps) else { return String::new() };
    let mut rest: Vec<String> =
        Kind::ALL.into_iter().filter(|&kind| kind != main && counts[kind.index()] > 0).map(|kind| count_text(kind, counts[kind.index()])).collect();
    let failed = failures(steps);
    if failed > 0 {
        rest.push(t!("chat.activity.failed", n = failed));
    }
    let lead = lead_text(main, counts[main.index()]);
    if rest.is_empty() { lead } else { format!("{lead}{LEAD_SEP}{}", rest.join(COUNT_SEP)) }
}

#[cfg(test)]
mod tests;
