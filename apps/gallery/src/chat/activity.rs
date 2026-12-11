//! Activity.
//!
//! A turn's steps folded into one line that says what was done, and the model's thoughts. Three
//! [`ActivityGroup`]s: one finished and shut ("Edited 2 files · 3 reads, 1 command"), one open
//! over a few step rows (the rows are plain text here: a tool call's row is another piece's),
//! and one still running, whose label shimmers until the button beside it finishes the step.
//! Then three [`Thoughts`]: shut ("Thought for 4s"), open over its reasoning as prose, and one
//! still thinking, which shows the live heading of its reasoning, shimmering.
//!
//! The state sits in a kernel slot (`ACTIVITY`) that the first press fills: until then the page
//! draws its start values (the open group open, the rest shut, one step running). Nothing ticks
//! by itself, so a still of the page, its golden, shows everything at rest: the shimmers rest
//! under Reduce motion, the arrows wait for the pointer.

use rune::{Cx, El, Tx, col, row};
use sleipnir_chat::activity::rules::{Kind, Step};
use sleipnir_chat::activity::thoughts::duration;
use sleipnir_chat::activity::{ActivityGroup, Thoughts};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// How wide the page's column of demos is.
const COLUMN_W: f32 = 520.0;
/// What the thoughts took, in seconds.
const THOUGHT_SECS: u64 = 4;
/// The reasoning the thoughts hold: two bold headings, the last the one a running thought shows.
const REASONING: &str = "**Reading the config**\n\nThe build reads `app.toml` first, so the flags in it matter.\n\n**Checking the tests**\n\nThen the test suite runs with those flags.";

/// Which fold a press flips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fold {
    Done,
    Open,
    Running,
    ThoughtDone,
    ThoughtOpen,
    ThoughtRunning,
}

/// The page's state: which folds are open, and whether the running group's last step is still
/// running.
pub struct ActivityState {
    open: [bool; 6],
    running: bool,
}

impl Default for ActivityState {
    fn default() -> Self {
        let mut open = [false; 6];
        open[Fold::Open as usize] = true;
        open[Fold::ThoughtOpen as usize] = true;
        Self { open, running: true }
    }
}

impl ActivityState {
    fn is_open(&self, fold: Fold) -> bool {
        self.open[fold as usize]
    }

    fn flip(&mut self, fold: Fold) {
        self.open[fold as usize] = !self.open[fold as usize];
    }
}

/// The page's state, put in the kernel's slots by the first press.
static ACTIVITY: Slot<ActivityState> = Slot::new();

/// Runs `f` on the page's state, creating it on the first press.
fn with_state(s: &mut App, f: impl FnOnce(&mut ActivityState)) {
    f(s.kernel.slots.get_or_default(&ACTIVITY));
}

/// A button that changes the page's state.
fn control(t: Theme, key: &str, label: &str, f: impl Fn(&mut ActivityState) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(move |s: &mut App, _: &mut Tx| with_state(s, &f)).build(t.k).key(key.to_owned())
}

/// A caption over a demo.
fn captioned(t: Theme, key: &str, caption: &str, demo: El) -> El {
    col().key(key.to_owned()).w(COLUMN_W).gap(SPACE.xs).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(demo)
}

/// A step's row in an open group, plain text.
fn step_row(t: Theme, key: &str, i: usize, words: &str) -> El {
    t.typeset(TextRole::Row, words.to_owned()).key(format!("{key}-step-{i}"))
}

/// The steps of the finished group: two files edited, three reads, one command.
fn finished() -> Vec<Step> {
    vec![Step::new(Kind::Read), Step::new(Kind::Read), Step::new(Kind::Edit).files(2), Step::new(Kind::Read), Step::new(Kind::Command)]
}

/// The steps of the open group: one file edited, a read, a command that failed.
fn mixed() -> Vec<Step> {
    vec![Step::new(Kind::Read), Step::new(Kind::Edit), Step::new(Kind::Command).failed(true)]
}

/// The steps of the running group: two reads and a search that has not finished.
fn under_way(running: bool) -> Vec<Step> {
    vec![Step::new(Kind::Read), Step::new(Kind::Read), Step::new(Kind::Search).running(running)]
}

fn press_for(fold: Fold) -> impl Fn(&mut App, &mut Tx) + 'static {
    move |s: &mut App, _: &mut Tx| with_state(s, |n| n.flip(fold))
}

fn groups(t: Theme, state: &ActivityState, reduced: bool) -> El {
    let group = |key: &str, fold: Fold, steps: &[Step], rows: &[&str]| {
        let rows = rows.iter().enumerate().map(|(i, words)| step_row(t, key, i, words)).collect();
        ActivityGroup::of(key, steps).rows(rows).open(state.is_open(fold)).reduced_motion(reduced).on_toggle(press_for(fold)).build(t)
    };
    let done = group("activity-done", Fold::Done, &finished(), &["Read crates/sleipnir-chat/src/lib.rs", "Edited apps/gallery/src/lib.rs"]);
    let open = group("activity-open", Fold::Open, &mixed(), &["Read Cargo.toml", "Edited crates/sleipnir-chat/src/lib.rs", "Ran cargo test, exit 1"]);
    let live = group("activity-running", Fold::Running, &under_way(state.running), &["Read src/main.rs", "Read src/lib.rs", "Searching for `todo`"]);
    let controls = row()
        .key("activity-controls")
        .gap(SPACE.sm)
        .child(control(t, "activity-finish", "Finish or restart the search", |n| n.running = !n.running))
        .child(control(t, "activity-reset", "Reset", |n| *n = ActivityState::default()));
    col()
        .key("activity-groups")
        .gap(SPACE.lg)
        .child(captioned(t, "activity-done-box", "Finished and shut: the main kind first, the rest as counts", done))
        .child(captioned(t, "activity-open-box", "Open: the steps stand in from a rail; a failure is counted", open))
        .child(captioned(t, "activity-running-box", "Running: the label shimmers while a step runs", live))
        .child(controls)
}

fn thoughts(t: Theme, state: &ActivityState, reduced: bool) -> El {
    let one = |key: &str, fold: Fold, running: bool| {
        let thoughts = Thoughts::new(key, REASONING).running(running).open(state.is_open(fold)).width(COLUMN_W).reduced_motion(reduced);
        let thoughts = if running { thoughts } else { thoughts.took(duration(THOUGHT_SECS)) };
        thoughts.on_toggle(press_for(fold)).build(t)
    };
    col()
        .key("activity-thoughts")
        .gap(SPACE.lg)
        .child(captioned(t, "activity-thought-shut-box", "Done and shut: how long it took", one("activity-thought-shut", Fold::ThoughtDone, false)))
        .child(captioned(
            t,
            "activity-thought-open-box",
            "Open: the reasoning as prose under the rail",
            one("activity-thought-open", Fold::ThoughtOpen, false),
        ))
        .child(captioned(
            t,
            "activity-thinking-box",
            "Thinking: the reasoning's last heading, shimmering",
            one("activity-thinking", Fold::ThoughtRunning, true),
        ))
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let state = match s.kernel.slots.try_get(&ACTIVITY) {
        Some(state) => state,
        None => {
            start = ActivityState::default();
            &start
        }
    };
    let reduced = cx.is_reduced_motion();
    page(
        t,
        "chat-activity",
        "Activity",
        "A turn's steps folded into one line that says what was done, and the model's thoughts.",
        vec![
            section(t, "section-groups", "Groups: press the line to open its steps", groups(t, state, reduced)),
            section(t, "section-thoughts", "Thoughts: Thought for 4s, or the live heading while it thinks", thoughts(t, state, reduced)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods, Runtime};
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Frames for the page's rows to lay out, and for a fade to rest.
    const SETTLE: usize = 120;
    const FRAME: f64 = 1.0 / 60.0;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&crate::DEF), true);
        rt.update(|s, _| views::open(s, "chat-activity"));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(FRAME);
        }
    }

    fn of(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no element keyed {key}"))
    }

    fn press(rt: &mut Runtime<App>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        settle(rt);
    }

    #[test]
    fn gallery_chat_activity_shows_groups_and_thoughts_at_rest() {
        let rt = opened();
        for key in [
            "activity-done-trigger",
            "activity-open-trigger",
            "activity-running-trigger",
            "activity-thought-shut-trigger",
            "activity-thought-open-trigger",
            "activity-thinking-trigger",
            "activity-finish",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(of(&rt, "activity-done-trigger").label.as_deref(), Some("Edited 2 files · 3 reads, 1 command"));
        assert_eq!(of(&rt, "activity-open-trigger").label.as_deref(), Some("Edited 1 file · 1 read, 1 command, 1 failed"));
        assert_eq!(of(&rt, "activity-running-trigger").label.as_deref(), Some("Read 2 files · 1 search"));
        assert_eq!(of(&rt, "activity-thought-shut-trigger").label.as_deref(), Some("Thought for 4s"));
        assert_eq!(of(&rt, "activity-thinking-trigger").label.as_deref(), Some("Checking the tests"));
        assert!(rt.state.kernel.slots.try_get(&ACTIVITY).is_none(), "no slot until the first press");
    }

    #[test]
    fn gallery_chat_activity_the_open_group_shows_its_steps_and_the_shut_ones_do_not() {
        let rt = opened();
        assert_eq!(of(&rt, "activity-open-trigger").expanded, Some(true));
        for i in 0..3 {
            assert!(shown(&rt, &format!("activity-open-step-{i}")), "step {i}");
        }
        for key in ["activity-done-step-0", "activity-running-step-0", "activity-thought-shut-text"] {
            assert!(!shown(&rt, key), "{key} waits for its group to open");
        }
        assert!(shown(&rt, "activity-thought-open-text"), "the open thought shows its reasoning");
    }

    #[test]
    fn gallery_chat_activity_a_press_opens_a_group_and_another_shuts_it() {
        let mut rt = opened();
        click(&mut rt, "activity-done-trigger");
        settle(&mut rt);
        assert!(shown(&rt, "activity-done-step-0"));
        assert_eq!(of(&rt, "activity-done-trigger").expanded, Some(true));
        assert!(rt.state.kernel.slots.get_or_default(&ACTIVITY).is_open(Fold::Done));
        click(&mut rt, "activity-done-trigger");
        settle(&mut rt);
        assert!(!shown(&rt, "activity-done-step-0"));
        click(&mut rt, "activity-open-rail");
        settle(&mut rt);
        assert!(!shown(&rt, "activity-open-step-0"), "the rail shuts an open group");
    }

    #[test]
    fn gallery_chat_activity_a_press_opens_a_thought() {
        let mut rt = opened();
        click(&mut rt, "activity-thought-shut-trigger");
        settle(&mut rt);
        assert!(shown(&rt, "activity-thought-shut-text"));
        click(&mut rt, "activity-thought-open-trigger");
        settle(&mut rt);
        assert!(!shown(&rt, "activity-thought-open-text"));
    }

    #[test]
    fn gallery_chat_activity_the_running_group_shimmers_until_its_step_finishes() {
        let mut rt = opened();
        assert!(shown(&rt, "sheen"), "a running label sweeps a band");
        assert_eq!(of(&rt, "activity-running-trigger").label.as_deref(), Some("Read 2 files · 1 search"));
        click(&mut rt, "activity-finish");
        settle(&mut rt);
        let still = rt.elements().iter().filter(|e| e.key.as_deref() == Some("sheen") && !e.exiting).count();
        assert_eq!(still, 1, "the thinking thought still shimmers, the group no longer does");
        click(&mut rt, "activity-reset");
        settle(&mut rt);
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("sheen") && !e.exiting).count(), 2, "reset starts the step again");
    }

    #[test]
    fn gallery_chat_activity_a_trigger_opens_from_the_keyboard() {
        let mut rt = opened();
        // The control after the groups has focus once pressed; one stop back is the last group's trigger.
        click(&mut rt, "activity-finish");
        rt.key(KeyEvent { key: Key::Tab, mods: Mods { shift: true, ..Mods::default() } });
        settle(&mut rt);
        assert!(of(&rt, "activity-running-trigger").focused, "the group's trigger is a Tab stop");
        press(&mut rt, Key::Enter);
        assert_eq!(of(&rt, "activity-running-trigger").expanded, Some(true), "Enter opens the focused group");
        assert!(shown(&rt, "activity-running-step-0"));
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!(of(&rt, "activity-running-trigger").expanded, Some(false), "and Space shuts it");
    }

    #[test]
    fn gallery_chat_activity_the_arrow_waits_for_the_pointer_on_a_shut_group() {
        let rt = opened();
        assert_eq!(of(&rt, "activity-done-arrow").opacity, 0.0, "hidden at rest");
        assert_eq!(of(&rt, "activity-open-arrow").opacity, 1.0, "open, it stays");
    }
}
