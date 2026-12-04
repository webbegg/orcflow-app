//! Characterization tests for the vendored kernel: the contracts the shell builds on.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_kernel::{
    CommandEntry, CommandRegistry, CommandTitle, Feature, Kernel, KernelBuilder, OverlayEffect, OverlayEntry, OverlayEvent, OverlayKind,
    OverlayStack, Phase, Slot, Stage, StateSlots,
};

#[derive(Default)]
struct S {
    on: bool,
}

fn noop(_: &mut S, _: &mut rune::Tx) {}
fn sys(_: &mut S, _: f64, _: &mut rune::Tx) -> bool {
    false
}

// --- overlays -----------------------------------------------------------------------------

fn dismissed(id: &'static str) -> OverlayEffect {
    OverlayEffect::Dismissed { id, restore_focus: None }
}

#[test]
fn escape_dismisses_only_the_topmost_overlay() {
    let mut stack = OverlayStack::default();
    stack.step(OverlayEvent::Push(OverlayEntry::new("palette", OverlayKind::Dialog)));
    stack.step(OverlayEvent::Push(OverlayEntry::new("menu", OverlayKind::Menu)));
    assert_eq!(stack.step(OverlayEvent::Escape), vec![dismissed("menu")]);
    assert_eq!(stack.top().map(|e| e.id), Some("palette"));
    assert_eq!(stack.step(OverlayEvent::Escape), vec![dismissed("palette")]);
    assert!(stack.is_empty());
    assert!(stack.step(OverlayEvent::Escape).is_empty(), "Escape on an empty stack does nothing");
}

#[test]
fn an_overlay_that_ignores_escape_stays_and_shields_those_below() {
    let mut stack = OverlayStack::default();
    stack.step(OverlayEvent::Push(OverlayEntry::new("below", OverlayKind::Dialog)));
    stack.step(OverlayEvent::Push(OverlayEntry::new("sticky", OverlayKind::Dialog).with_dismiss_on_escape(false)));
    assert!(stack.step(OverlayEvent::Escape).is_empty());
    assert_eq!(stack.len(), 2);
}

#[test]
fn pushing_an_open_overlay_moves_it_to_the_top_and_close_restores_focus() {
    let mut stack = OverlayStack::default();
    stack.step(OverlayEvent::Push(OverlayEntry::new("a", OverlayKind::Popover).with_return_focus("button-a")));
    stack.step(OverlayEvent::Push(OverlayEntry::new("b", OverlayKind::Popover)));
    stack.step(OverlayEvent::Push(OverlayEntry::new("a", OverlayKind::Popover).with_return_focus("button-a")));
    assert_eq!(stack.len(), 2);
    assert_eq!(stack.top().map(|e| e.id), Some("a"));
    assert_eq!(
        stack.step(OverlayEvent::Close("a")),
        vec![OverlayEffect::Dismissed { id: "a", restore_focus: Some("button-a".into()) }]
    );
}

#[test]
fn clear_kind_dismisses_every_overlay_of_that_kind_top_first() {
    let mut stack = OverlayStack::default();
    stack.step(OverlayEvent::Push(OverlayEntry::new("t1", OverlayKind::Toast)));
    stack.step(OverlayEvent::Push(OverlayEntry::new("d", OverlayKind::Dialog)));
    stack.step(OverlayEvent::Push(OverlayEntry::new("t2", OverlayKind::Toast)));
    assert_eq!(stack.step(OverlayEvent::ClearKind(OverlayKind::Toast)), vec![dismissed("t2"), dismissed("t1")]);
    assert_eq!(stack.entries().iter().map(|e| e.id).collect::<Vec<_>>(), ["d"]);
}

// --- slots --------------------------------------------------------------------------------

static COUNT: Slot<u32> = Slot::new();
static NAME: Slot<String> = Slot::new();

#[test]
fn slots_hold_typed_state_seeded_by_the_builder() {
    let mut builder = KernelBuilder::<S>::new();
    builder.register_slot(&COUNT).register_slot_with(&NAME, "orc".to_string());
    let mut kernel = builder.build();
    *kernel.slots.get_mut(&COUNT) += 2;
    assert_eq!(*kernel.slots.get(&COUNT), 2);
    assert_eq!(kernel.slots.get(&NAME), "orc");

    let empty = StateSlots::new();
    assert!(empty.try_get(&COUNT).is_none(), "an unregistered slot reads as absent");
}

// --- scheduler ----------------------------------------------------------------------------

const INGEST: Stage = Stage::new(Phase::Ingest, "ingest");
const REACT: Stage = Stage::new(Phase::React, "react");

#[test]
fn systems_in_a_stage_run_after_their_dependencies_then_by_name() {
    let mut builder = KernelBuilder::<S>::new();
    builder.add_stages(&[INGEST, REACT]);
    builder.schedule(INGEST, "c", sys).after("z");
    builder.schedule(INGEST, "z", sys);
    builder.schedule(INGEST, "a", sys);
    builder.schedule(REACT, "r", sys).after("c");
    let kernel = builder.build();
    assert_eq!(kernel.scheduler.system_names(Phase::Ingest).collect::<Vec<_>>(), ["a", "z", "c"]);
    assert_eq!(kernel.scheduler.system_names(Phase::React).collect::<Vec<_>>(), ["r"]);
}

#[test]
#[should_panic(expected = "dependency cycle")]
fn a_dependency_cycle_fails_at_build() {
    let mut builder = KernelBuilder::<S>::new();
    builder.add_stage(INGEST);
    builder.schedule(INGEST, "a", sys).after("b");
    builder.schedule(INGEST, "b", sys).after("a");
    builder.build();
}

#[test]
#[should_panic(expected = "undeclared stage")]
fn a_system_on_an_undeclared_stage_fails_at_build() {
    let mut builder = KernelBuilder::<S>::new();
    builder.schedule(REACT, "a", sys);
    builder.build();
}

// --- commands -----------------------------------------------------------------------------

fn only_when_on(s: &S) -> bool {
    s.on
}

#[test]
fn commands_list_by_order_replace_by_id_and_resolve_slashes() {
    let mut reg = CommandRegistry::<S>::new();
    reg.register(CommandEntry::from_static("b", "B", 20, noop).slash("bee"));
    reg.register(CommandEntry::from_static("a", "A", 10, noop));
    reg.register(CommandEntry::from_static("b", "B2", 5, noop).slash("bee"));
    assert_eq!(reg.iter().map(|c| c.id).collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(reg.get("b").map(|c| c.title_text()), Some("B2"));
    assert_eq!(reg.by_slash("/bee").map(|c| c.id), Some("b"));
    assert!(reg.unregister("b").is_some());
    assert!(reg.by_slash("bee").is_none());
}

#[test]
fn a_localized_title_resolves_through_the_catalog() {
    let entry = CommandEntry::<S>::from_key("sidebar.toggle", orcflow_i18n::key!("command.sidebar.toggle"), 0, noop);
    assert_eq!(entry.title_text(), "Toggle sidebar");
    assert!(entry.keybind("mod+b").chord().is_some());
}

#[test]
fn disabled_commands_are_not_listed() {
    let mut reg = CommandRegistry::<S>::new();
    reg.register(CommandEntry::from_static("x", "X", 0, noop).when(only_when_on));
    assert_eq!(reg.enabled(&S { on: false }).count(), 0);
    assert_eq!(reg.enabled(&S { on: true }).count(), 1);
}

// --- features -----------------------------------------------------------------------------

struct Zoom;
impl Feature<S> for Zoom {
    fn id(&self) -> &'static str {
        "zoom"
    }
    fn register(&self, b: &mut KernelBuilder<S>) {
        b.add_command(CommandEntry::from_static("zoom.in", "Zoom in", 0, noop));
    }
}

#[test]
fn a_feature_registers_once() {
    let mut builder = Kernel::<S>::builder();
    builder.with_feature(&Zoom).with_feature(&Zoom);
    let kernel = builder.build();
    assert_eq!(kernel.features(), ["zoom"]);
    assert_eq!(kernel.commands.len(), 1);
}

/// An app's own catalog names a command through a function, read each time it's shown.
#[test]
fn a_title_can_come_from_a_function() {
    let entry = CommandEntry::<S>::new("hop", CommandTitle::Fn(|| "Hop about"), 0, noop);
    assert_eq!(entry.title_text(), "Hop about");
    assert_eq!(CommandTitle::Fn(|| "Hop about"), CommandTitle::Static("Hop about"), "titles compare by their text");
    assert_ne!(CommandTitle::Fn(|| "Hop"), CommandTitle::Static("Skip"));
    let key = CommandTitle::Key(orcflow_i18n::key!("command.sidebar.toggle"));
    assert_eq!(key, CommandTitle::Fn(|| "Toggle sidebar"), "a catalog key, by its text in the current language");
    assert_ne!(key, CommandTitle::Static("Toggle"));
}
