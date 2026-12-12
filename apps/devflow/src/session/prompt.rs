//! Role prompts (S5): a role session's first prompt names, by absolute path, the `SKILL.md` it
//! follows under the skills folder (D10) and the flow's files in the project's `.scratch/<slug>/`.
//! The research and planning prompts open with the request's kind and add S7's rules; the rules
//! the other roles add (S10, S11) are appended by the tasks that build those roles.

use std::path::Path;

use crate::config::Role;
use crate::flow::triage::Kind;

/// What a Retry (D26) says to a session that still exists.
pub const CONTINUE: &str = "Continue where you stopped.";

/// The git rule of the sessions that work in the user's own checkout (research and planning).
const GIT_RULE: &str =
    "Run no git command that changes refs, the index or the working tree (no commit, stash, checkout, reset, merge), and never push.";

/// The rules of the roles that work in a worktree (implementer, merger, fix, diagnose; S10).
/// The sidecar's config also asks before `git push*`.
pub const BRANCH_RULES: &str = "Branch safety: commit only on your own branch, never push, never create, move, delete or check out another branch.\n";

/// The skill a role follows: its folder under the skills folder. The merger follows
/// `<agentsDir>/merger.md` alone (S10): `implement-spec` orchestrates a whole build, making
/// branches and starting implementers, which its branch-safety rules forbid.
pub fn skill(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Research => "research",
        Role::Planning => "feature-flow",
        Role::Implementer | Role::Fix => "tdd",
        Role::Merger => return None,
        Role::Diagnose => "diagnosing-bugs",
        Role::CodeReview => "code-review",
        Role::Retro => "retro",
    })
}

/// `role`'s first prompt for flow `slug`, whose files are in `flow_dir` (absolute), with the
/// skills under `skills_dir` (absolute). A planning session runs feature-flow `resume <slug>` on
/// the `FLOW.md` devflow wrote, so a new one (D26) picks the flow up where it is.
pub fn role_prompt(role: Role, skills_dir: &Path, flow_dir: &Path, slug: &str) -> String {
    role_prompt_for(role, skills_dir, flow_dir, slug, None)
}

/// [`role_prompt`] for a flow of `kind`: the research and planning prompts open with "This is a
/// `<kind>` request." (feature-flow still decides the route), then follow S7's rules.
pub fn role_prompt_for(role: Role, skills_dir: &Path, flow_dir: &Path, slug: &str, kind: Option<Kind>) -> String {
    let mut text = String::new();
    if let (Some(kind), Role::Research | Role::Planning) = (kind, role) {
        text.push_str(&format!("This is a {} request.\n", kind.as_str()));
    }
    text.push_str(&format!("You are devflow's {} session for the flow `{slug}`.\n", role.key()));
    if let Some(skill) = skill(role) {
        text.push_str(&format!("Follow the skill at {} (read it first).\n", skills_dir.join(skill).join("SKILL.md").display()));
    }
    text.push_str(&format!("The flow's files are in {}: FLOW.md, research.md, the spec and issues/.\n", flow_dir.display()));
    match role {
        Role::Research => text.push_str(&research_rules(flow_dir)),
        Role::Planning => {
            text.push_str(&format!("Run feature-flow `resume {slug}` on {}.\n", flow_dir.join("FLOW.md").display()));
            text.push_str(&planning_rules(flow_dir));
        }
        Role::Implementer | Role::Merger | Role::Fix | Role::Diagnose => text.push_str(BRANCH_RULES),
        Role::CodeReview | Role::Retro => {}
    }
    text
}

/// What a build session's prompt names (S10): the pack's folders, the flow's, and the
/// integration branch.
pub struct Build<'a> {
    /// The skills folder (absolute).
    pub skills_dir: &'a Path,
    /// The pack's agents folder (absolute), see [`crate::config::agents_dir`].
    pub agents_dir: &'a Path,
    /// `<project>/.scratch/<slug>` (absolute).
    pub flow_dir: &'a Path,
    pub slug: &'a str,
    /// `devflow/<slug>/integration`.
    pub integration: &'a str,
}

/// The implementer's prompt (S10): the generic role prompt with its branch-safety rules, then
/// absolute paths to the spec, the ticket at `ticket_file`, `tdd`'s `SKILL.md` and
/// `<agentsDir>/implementer.md`, its own `branch` and the integration branch, and the job:
/// commit on your branch, merge the integration tip in, then stop.
pub fn implementer_prompt(b: &Build, ticket_file: &Path, branch: &str) -> String {
    let mut text = role_prompt(Role::Implementer, b.skills_dir, b.flow_dir, b.slug);
    text.push_str(&format!(
        "Your ticket is {ticket}; the spec is {spec}.\nRead {tdd}, then follow it, and the instructions in {agent}.\nYou work on branch `{branch}`, in your own worktree. The integration branch is `{integration}`.\nImplement the ticket, then commit on your branch, merge the integration tip in, then stop.\n",
        ticket = ticket_file.display(),
        spec = b.flow_dir.join("spec.md").display(),
        tdd = b.skills_dir.join("tdd").join("SKILL.md").display(),
        agent = b.agents_dir.join("implementer.md").display(),
        integration = b.integration,
    ));
    text
}

/// The merger's prompt (S10), for a conflict in `branch`'s merge: the generic role prompt with
/// its branch-safety rules, then `<agentsDir>/merger.md` and the branch to merge into the
/// integration branch, whose worktree it works in.
pub fn merger_prompt(b: &Build, branch: &str) -> String {
    let mut text = role_prompt(Role::Merger, b.skills_dir, b.flow_dir, b.slug);
    text.push_str(&format!(
        "Follow the instructions in {agent}.\nMerge branch `{branch}` into the integration branch `{integration}`, which is checked out in your worktree, resolve its conflicts, commit the merge, and stop with a clean worktree.\n",
        agent = b.agents_dir.join("merger.md").display(),
        integration = b.integration,
    ));
    text
}

/// `flow_dir`'s path with a trailing slash, as the rules name the folder.
fn folder(flow_dir: &Path) -> String {
    format!("{}/", flow_dir.display())
}

/// The research session's job (S7): explore, write `research.md`, change nothing.
fn research_rules(flow_dir: &Path) -> String {
    format!(
        "Explore the project for the request in {flow}, write {research}, and change no code.\n{GIT_RULE}\n",
        flow = flow_dir.join("FLOW.md").display(),
        research = flow_dir.join("research.md").display(),
    )
}

/// The planning session's rules (S7), with the absolute spec and issues paths.
fn planning_rules(flow_dir: &Path) -> String {
    let research = flow_dir.join("research.md");
    let spec = flow_dir.join("spec.md");
    let issues = flow_dir.join("issues").join("NN-<slug>.md");
    let folder = folder(flow_dir);
    format!(
        "Use {research} as evidence. In one unbroken context, as the skill requires, do the route, Grill, Spec and Tickets.\n\
         Rules:\n\
         - The tracker is local files, whatever docs/agents/issue-tracker.md says: the spec is {spec} and each ticket is {issues}. Phase 0 (Setup) is skipped.\n\
         - Every question to the user goes through the question tool, one round per form (grill rounds, route approval, ticket quiz).\n\
         - Never ask the user to run /new or /compact.\n\
         - {GIT_RULE}\n\
         - When the user approves the route, set `Status: approved` in FLOW.md as well as logging it.\n\
         - On a bug route, stop after the route is approved (devflow runs Diagnose).\n\
         - If the route needs Map or Prototype, write that in FLOW.md and stop: devflow shows \"Paused: needs <phase>\", and the user continues in a plain session.\n\
         - Stop when Tickets is done, and never start Build.\n\
         - Write only {folder} and what the skills write (GLOSSARY.md, ADRs), never code.\n",
        spec = spec.display(),
        issues = issues.display(),
        research = research.display(),
    )
}
