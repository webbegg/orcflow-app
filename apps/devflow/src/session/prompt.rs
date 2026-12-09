//! Role prompts (S5): a role session's first prompt names, by absolute path, the `SKILL.md` it
//! follows under the skills folder (D10) and the flow's files in the project's `.scratch/<slug>/`.
//! The rules each role adds (S7, S10, S11) are appended by the tasks that build those roles.

use std::path::Path;

use crate::config::Role;

/// What a Retry (D26) says to a session that still exists.
pub const CONTINUE: &str = "Continue where you stopped.";

/// The skill a role follows: its folder under the skills folder.
pub fn skill(role: Role) -> &'static str {
    match role {
        Role::Research => "research",
        Role::Planning => "feature-flow",
        Role::Implementer | Role::Fix => "tdd",
        Role::Merger => "implement-spec",
        Role::Diagnose => "diagnosing-bugs",
        Role::CodeReview => "code-review",
        Role::Retro => "retro",
    }
}

/// `role`'s first prompt for flow `slug`, whose files are in `flow_dir` (absolute), with the
/// skills under `skills_dir` (absolute). A planning session runs feature-flow `resume <slug>` on
/// the `FLOW.md` devflow wrote, so a new one (D26) picks the flow up where it is.
pub fn role_prompt(role: Role, skills_dir: &Path, flow_dir: &Path, slug: &str) -> String {
    let skill = skills_dir.join(skill(role)).join("SKILL.md");
    let mut text = format!(
        "You are devflow's {} session for the flow `{slug}`.\nFollow the skill at {} (read it first).\nThe flow's files are in {}: FLOW.md, research.md, the spec and issues/.\n",
        role.key(),
        skill.display(),
        flow_dir.display()
    );
    if role == Role::Planning {
        text.push_str(&format!("Run feature-flow `resume {slug}` on {}.\n", flow_dir.join("FLOW.md").display()));
    }
    text
}
