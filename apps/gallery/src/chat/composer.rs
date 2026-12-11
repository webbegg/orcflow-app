//! Composer.
//!
//! Where the user writes: it grows with the text, sends on Enter and becomes Stop while a reply runs.
//!
//! A live [`Composer`] with a leading `+` (a ghost button that does nothing) and two removable
//! attachments. Typing grows it from one line to [`COMPOSER_MAX_H`]; Enter sends (Shift+Enter
//! breaks the line, a blank text never sends) and the text lands in the Sent list under it. The
//! Busy button stands for a running reply: Send becomes Stop, and Stop (the button, or Escape in
//! the field) ends it. The state sits in a kernel slot (`COMPOSER`) the first keystroke or press
//! fills: until then the page draws its start values, so it needs no feature in `lib.rs`. At
//! rest (its golden) the field is empty with its placeholder, both attachments are shown and the
//! reply is not running.
//!
//! Keys: the composer `composer` (its parts `composer-text`, `composer-submit`,
//! `composer-chips-chip-<id>`), the plus `composer-plus`, the list `composer-sent` with its rows
//! `composer-sent-<n>`, the toggle `composer-busy`.

use rune::{Cx, El, TextEdit, Tx, col, row};
use sleipnir_chat::composer::{Attachment, COMPOSER_MAX_H, Composer};
use sleipnir_kernel::Slot;
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The demo's width: a composer in a column as wide as a chat's.
const DEMO_W: f32 = 560.0;

/// The page's state: the text, what was sent, whether a reply runs and the attachments.
pub struct ComposerState {
    edit: TextEdit,
    sent: Vec<String>,
    busy: bool,
    files: Vec<Attachment>,
}

impl Default for ComposerState {
    fn default() -> Self {
        Self {
            edit: TextEdit::new(""),
            sent: Vec::new(),
            busy: false,
            files: vec![Attachment::new("notes", "design-notes.md", "Markdown"), Attachment::new("shot", "screenshot.png", "PNG")],
        }
    }
}

/// The page's state, put in the kernel's slots by the first keystroke or press.
static COMPOSER: Slot<ComposerState> = Slot::new();

fn state(s: &mut App) -> &mut ComposerState {
    s.kernel.slots.get_or_default(&COMPOSER)
}

/// Send: the trimmed text goes to the Sent list and the field empties (keeping its focus).
fn send(s: &mut App, _: &mut Tx) {
    let st = state(s);
    let text = st.edit.text.trim().to_owned();
    if !text.is_empty() {
        st.sent.push(text);
        st.edit.clear();
    }
}

fn composer(t: Theme, st: &ComposerState, reduced: bool) -> El {
    let plus = IconButton::new(&icons::PLUS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .label("Add")
        .on_press(|_: &mut App, _: &mut Tx| {})
        .build(t.k)
        .key("composer-plus");
    Composer::new("composer", &st.edit)
        .on_edit(|s: &mut App| &mut state(s).edit)
        .on_submit(send)
        .busy(st.busy)
        .reduced_motion(reduced)
        .on_stop(|s: &mut App, _: &mut Tx| state(s).busy = false)
        .leading(vec![plus])
        .attachments(st.files.clone())
        .on_remove(|s: &mut App, id: &str, _: &mut Tx| state(s).files.retain(|f| f.id != id))
        .build(t)
}

/// What was sent, a line each, or a faint line saying nothing was.
fn sent(t: Theme, st: &ComposerState) -> El {
    let list = col().key("composer-sent").w_full().gap(SPACE.xs);
    if st.sent.is_empty() {
        return list.child(t.typeset(TextRole::Description, "Nothing sent yet").key("composer-sent-empty").color(t.faint()));
    }
    let rows = st.sent.iter().enumerate().map(|(i, text)| {
        row()
            .key(format!("composer-sent-{i}"))
            .w_full()
            .px(SPACE.md)
            .py(SPACE.xs)
            .radius(RADIUS.md)
            .fill(t.k.c.layer_02)
            .child(t.typeset(TextRole::Body, text.clone()).key(format!("composer-sent-{i}-text")).color(t.text()).wrap())
    });
    list.children(rows)
}

fn busy_toggle(t: Theme, busy: bool) -> El {
    let label = if busy { "Busy: on" } else { "Busy: off" };
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .pressed(busy)
        .on_press(|s: &mut App, _: &mut Tx| {
            let st = state(s);
            st.busy = !st.busy;
        })
        .build(t.k)
        .key("composer-busy")
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let st = match s.kernel.slots.try_get(&COMPOSER) {
        Some(st) => st,
        None => {
            start = ComposerState::default();
            &start
        }
    };
    let demo = col()
        .key("composer-demo")
        .items_start()
        .w_full()
        .max_w(DEMO_W)
        .gap(SPACE.lg)
        .child(composer(t, st, cx.is_reduced_motion()))
        .child(busy_toggle(t, st.busy))
        .child(sent(t, st));
    page(
        t,
        "chat-composer",
        "Composer",
        "Where the user writes: it grows with the text, sends on Enter and becomes Stop while a reply runs.",
        vec![section(
            t,
            "section-composer",
            &format!("Live: Enter sends, Shift+Enter breaks the line, and it grows to {COMPOSER_MAX_H} pt before it scrolls"),
            demo,
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::{Key, Mods, Runtime};
    use sleipnir_shell::testing::{click, press, runtime_for, shown, type_text};
    use sleipnir_shell::views;

    /// Enough frames for the page's rows to lay out, and for the dock to grow.
    const SETTLE: usize = 90;
    const FRAME: f32 = 1.0 / 60.0;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(f64::from(FRAME));
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "chat-composer"));
        settle(&mut rt);
        rt
    }

    fn state_of(rt: &Runtime<App>) -> &ComposerState {
        rt.state.kernel.slots.try_get(&COMPOSER).expect("the first press filled the slot")
    }

    fn typed(rt: &mut Runtime<App>, text: &str) {
        click(rt, "composer-text");
        for ch in text.chars() {
            type_text(rt, &ch.to_string());
        }
    }

    fn label_of(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    fn height(rt: &Runtime<App>, key: &str) -> f32 {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map_or(0.0, |e| e.rect[3])
    }

    #[test]
    fn gallery_chat_composer_rests_empty_with_two_attachments_and_nothing_running() {
        let rt = opened();
        for key in [
            "composer",
            "composer-text",
            "composer-submit",
            "composer-plus",
            "composer-chips-chip-notes",
            "composer-chips-chip-shot",
            "composer-busy",
            "composer-sent-empty",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(label_of(&rt, "composer-submit").as_deref(), Some("Send"));
        assert!(rt.state.kernel.slots.try_get(&COMPOSER).is_none(), "no slot until the first keystroke or press");
    }

    #[test]
    fn gallery_chat_composer_enter_sends_the_text_to_the_list_and_keeps_the_field() {
        let mut rt = opened();
        typed(&mut rt, "hello there");
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(state_of(&rt).sent, ["hello there"]);
        assert!(state_of(&rt).edit.text.is_empty(), "the field emptied");
        assert!(shown(&rt, "composer-sent-0") && !shown(&rt, "composer-sent-empty"));
        type_text(&mut rt, "a");
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(state_of(&rt).sent, ["hello there", "a"], "it kept its focus: the next message types straight in");
    }

    #[test]
    fn gallery_chat_composer_shift_enter_breaks_the_line_and_a_blank_text_does_not_send() {
        let mut rt = opened();
        click(&mut rt, "composer-text");
        press(&mut rt, Key::Enter, Mods::default());
        type_text(&mut rt, " ");
        press(&mut rt, Key::Enter, Mods::default());
        assert!(state_of(&rt).sent.is_empty(), "blank sends nothing");
        type_text(&mut rt, "a");
        press(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
        type_text(&mut rt, "b");
        assert_eq!(state_of(&rt).edit.text, " a\nb");
        assert!(state_of(&rt).sent.is_empty());
    }

    #[test]
    fn gallery_chat_composer_the_field_grows_with_its_lines() {
        let mut rt = opened();
        let one = height(&rt, "composer-text");
        typed(&mut rt, "a");
        for _ in 0..3 {
            press(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
            type_text(&mut rt, "b");
        }
        settle(&mut rt);
        assert!(height(&rt, "composer-text") > one, "four lines are taller than one");
        assert!(height(&rt, "composer-text") <= COMPOSER_MAX_H);
    }

    #[test]
    fn gallery_chat_composer_the_send_button_sends_and_is_disabled_when_blank() {
        let mut rt = opened();
        click(&mut rt, "composer-submit");
        assert!(rt.state.kernel.slots.try_get(&COMPOSER).is_none_or(|st| st.sent.is_empty()), "nothing to send");
        typed(&mut rt, "via the button");
        click(&mut rt, "composer-submit");
        assert_eq!(state_of(&rt).sent, ["via the button"]);
    }

    #[test]
    fn gallery_chat_composer_busy_swaps_send_for_stop_and_stop_ends_it() {
        let mut rt = opened();
        click(&mut rt, "composer-busy");
        settle(&mut rt);
        assert!(state_of(&rt).busy);
        assert_eq!(label_of(&rt, "composer-submit").as_deref(), Some("Stop"));
        click(&mut rt, "composer-submit");
        settle(&mut rt);
        assert!(!state_of(&rt).busy, "Stop ended the reply");
        assert_eq!(label_of(&rt, "composer-submit").as_deref(), Some("Send"));
    }

    #[test]
    fn gallery_chat_composer_escape_in_the_field_stops_a_running_reply() {
        let mut rt = opened();
        click(&mut rt, "composer-busy");
        click(&mut rt, "composer-text");
        press(&mut rt, Key::Escape, Mods::default());
        assert!(!state_of(&rt).busy);
    }

    #[test]
    fn gallery_chat_composer_an_attachment_is_removed_by_its_button() {
        let mut rt = opened();
        click(&mut rt, "composer-chips-chip-notes-remove");
        settle(&mut rt);
        assert!(!shown(&rt, "composer-chips-chip-notes") && shown(&rt, "composer-chips-chip-shot"));
        click(&mut rt, "composer-chips-chip-shot-remove");
        settle(&mut rt);
        assert!(!shown(&rt, "composer-chips"), "no chips, no strip");
    }

    #[test]
    fn gallery_chat_composer_the_leading_plus_does_nothing() {
        let mut rt = opened();
        click(&mut rt, "composer-plus");
        assert!(state_of_or_default_unchanged(&rt));
    }

    /// Whatever the page state holds is what it started with (a press on `+` may fill the slot).
    fn state_of_or_default_unchanged(rt: &Runtime<App>) -> bool {
        let start = ComposerState::default();
        rt.state.kernel.slots.try_get(&COMPOSER).is_none_or(|st| st.sent.is_empty() && !st.busy && st.files == start.files && st.edit.text.is_empty())
    }
}
