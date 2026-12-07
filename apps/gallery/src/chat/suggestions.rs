//! Suggestions.
//!
//! Mentions and commands, offered as you type `@` or `/`.
//!
//! A live [`Composer`] with the list [`Suggestions`] over it. A `/` at the start of the text
//! opens the commands (`/clear`, `/compact`, `/review`, `/model`, each with a description and
//! some with keys); an `@` after a space, or at the start, opens files to mention (a name over
//! its muted folder). Typing narrows the list; Up and Down move the highlight and loop, Enter
//! and Tab pick it (a pick is plain `/name ` or `@name ` text in the field), Escape closes the
//! list and typing opens it again; a press on a row picks it and a press away from the list
//! closes it. The keys go through the composer's `on_key`, so with no list open Enter sends as
//! it always does. The Searching toggle shows the line a mention list ends with while the app's
//! file search has not answered.
//!
//! The state sits in a kernel slot (`SUGGEST`) the first keystroke or press fills: until then
//! the page draws its start values, so it needs no feature in `lib.rs`. At rest (its golden)
//! the draft is `/` and the Commands list is open over the composer.
//!
//! Keys: the composer `suggest-composer` (its parts `suggest-composer-text`,
//! `suggest-composer-box`), the list `suggest` (rows `suggest-option-<id>`), the toggle
//! `suggest-searching`, the sent list `suggest-sent` with rows `suggest-sent-<n>`.

use orcflow_chat::composer::Composer;
use orcflow_chat::suggest::{Item, Kind, Nav, Suggestions, Trigger, apply_edit, filter, route, step};
use orcflow_kernel::Slot;
use orcflow_shell::App;
use orcflow_ui::elements::{Button, ButtonVariant};
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use orcflow_ui::icons;
use orcflow_ui::palette::Pal;
use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, col, row};

use crate::page::{page, section};

/// The demo's width: a composer in a column as wide as a chat's.
const DEMO_W: f32 = 560.0;
/// The room the demo holds, the list's included: it floats above the composer, at the foot.
const DEMO_H: f32 = 300.0;
/// What the draft holds at the start: a slash, so the commands are open.
const START: &str = "/";
const COMPOSER: &str = "suggest-composer";
const LIST: &str = "suggest";

/// The commands, each a name, what it does and, for some, the keys that run it elsewhere.
fn commands() -> Vec<Item> {
    vec![
        Item::new("clear", "clear").detail("Clear the conversation").keys(["Ctrl", "L"]).icon(&icons::TRASH),
        Item::new("compact", "compact").detail("Summarise the conversation to free room").icon(&icons::OUTLINE_TEXT),
        Item::new("review", "review").detail("Review the changes in the working tree").icon(&icons::MAGNIFYING_GLASS),
        Item::new("model", "model").detail("Switch the model").keys(["Ctrl", "M"]).icon(&icons::CUBE),
    ]
}

/// The files to mention, each a name over its folder.
fn files() -> Vec<Item> {
    [
        ("main.rs", "apps/desktop/src"),
        ("lib.rs", "crates/orcflow-chat/src"),
        ("dock.rs", "crates/orcflow-chat/src/composer"),
        ("README.md", "docs"),
        ("Cargo.toml", "crates/orcflow-chat"),
        ("mod.rs", "crates/orcflow-chat/src/suggest"),
    ]
    .into_iter()
    .map(|(name, folder)| Item::new(format!("{folder}/{name}"), name).detail(folder).icon(&icons::FILE_DOCUMENT))
    .collect()
}

/// The page's state: the draft, the highlight, whether the list was closed by hand, whether the
/// file search is said to run, and what was sent.
pub struct SuggestState {
    edit: TextEdit,
    active: usize,
    dismissed: bool,
    searching: bool,
    sent: Vec<String>,
}

impl Default for SuggestState {
    fn default() -> Self {
        Self { edit: TextEdit::new(START), active: 0, dismissed: false, searching: false, sent: Vec::new() }
    }
}

impl SuggestState {
    /// The trigger at the caret and the items its query keeps, while the list is open.
    fn list(&self) -> Option<(Trigger, Vec<Item>)> {
        if self.dismissed {
            return None;
        }
        let trigger = Trigger::of(&self.edit)?;
        let pool = match trigger.kind {
            Kind::Mention => files(),
            Kind::Command => commands(),
        };
        let kept = filter(&pool, &trigger.query).into_iter().cloned().collect();
        Some((trigger, kept))
    }

    /// The highlighted row of `len`: the highlight held to the rows there are.
    fn at(&self, len: usize) -> Option<usize> {
        len.checked_sub(1).map(|last| self.active.min(last))
    }

    /// The item `id` of the open list written into the draft.
    fn pick(&mut self, id: &str) {
        let Some((trigger, kept)) = self.list() else { return };
        if let Some(item) = kept.iter().find(|item| item.id == id) {
            apply_edit(&mut self.edit, &trigger, item);
            self.active = 0;
        }
    }
}

/// The page's state, put in the kernel's slots by the first keystroke or press.
static SUGGEST: Slot<SuggestState> = Slot::new();

fn state(s: &mut App) -> &mut SuggestState {
    s.kernel.slots.get_or_default(&SUGGEST)
}

/// Whether `ev` changes the text: after it the list opens again if it was closed by hand, and
/// the highlight starts at the first row.
fn edits(ev: &KeyEvent) -> bool {
    matches!(ev.key, Key::Text(_) | Key::Backspace | Key::Delete)
}

/// The field's keys: while a list is open the arrows, Enter, Tab and Escape steer it (`route`);
/// everything else is the field's.
fn keys(s: &mut App, ev: &KeyEvent, _: &mut Tx) -> bool {
    let st = state(s);
    let Some((trigger, kept)) = st.list() else {
        if edits(ev) {
            st.dismissed = false;
            st.active = 0;
        }
        return false;
    };
    match route(ev, st.edit.is_composing()) {
        Some(Nav::Move(delta)) => {
            st.active = step(st.at(kept.len()), kept.len(), delta).unwrap_or(0);
            !kept.is_empty()
        }
        Some(Nav::Pick) => match st.at(kept.len()) {
            Some(at) => {
                apply_edit(&mut st.edit, &trigger, &kept[at]);
                st.active = 0;
                true
            }
            None => false,
        },
        Some(Nav::Close) => {
            st.dismissed = true;
            true
        }
        None => {
            if edits(ev) {
                st.active = 0;
            }
            false
        }
    }
}

/// Send: the trimmed text goes to the Sent list and the field empties (keeping its focus).
fn send(s: &mut App, _: &mut Tx) {
    let st = state(s);
    let text = st.edit.text.trim().to_owned();
    if !text.is_empty() {
        st.sent.push(text);
        st.edit.clear();
        st.dismissed = false;
        st.active = 0;
    }
}

/// What was sent, a line each, or a faint line saying nothing was.
fn sent(t: Theme, st: &SuggestState) -> El {
    let list = col().key("suggest-sent").w_full().gap(SPACE.xs);
    if st.sent.is_empty() {
        return list.child(t.typeset(TextRole::Description, "Nothing sent yet").key("suggest-sent-empty").color(t.faint()));
    }
    let rows = st.sent.iter().enumerate().map(|(i, text)| {
        row()
            .key(format!("suggest-sent-{i}"))
            .w_full()
            .px(SPACE.md)
            .py(SPACE.xs)
            .radius(RADIUS.md)
            .fill(t.k.c.layer_02)
            .child(t.typeset(TextRole::Body, text.clone()).key(format!("suggest-sent-{i}-text")).color(t.text()).wrap())
    });
    list.children(rows)
}

fn searching_toggle(t: Theme, on: bool) -> El {
    let label = if on { "Searching: on" } else { "Searching: off" };
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .pressed(on)
        .on_press_tx(|s: &mut App, _: &mut Tx| {
            let st = state(s);
            st.searching = !st.searching;
        })
        .build(t.k)
        .key("suggest-searching")
}

/// The composer, and over it the list while one is open.
fn live(t: Theme, st: &SuggestState, reduced: bool, layer: &mut Vec<El>) -> El {
    let composer = Composer::new(COMPOSER, &st.edit)
        .on_edit(|s: &mut App| &mut state(s).edit)
        .on_submit(send)
        .on_key(keys)
        .placeholder("Type / for commands or @ to mention a file")
        .reduced_motion(reduced)
        .build(t);
    if let Some((trigger, kept)) = st.list() {
        Suggestions::new(LIST, COMPOSER)
            .kind(trigger.kind)
            .items(&kept)
            .active(st.at(kept.len()))
            .searching(st.searching && trigger.kind == Kind::Mention)
            .on_pick(|s: &mut App, id: &str, tx: &mut Tx| {
                state(s).pick(id);
                tx.focus(format!("{COMPOSER}-text"), true);
            })
            .on_active(|s: &mut App, i| state(s).active = i)
            .on_close(|s: &mut App| state(s).dismissed = true)
            .build(t, layer);
    }
    col().key("suggest-live").w_full().h(DEMO_H).justify_end().child(composer)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let start;
    let st = match s.kernel.slots.try_get(&SUGGEST) {
        Some(st) => st,
        None => {
            start = SuggestState::default();
            &start
        }
    };
    let demo = col()
        .key("suggest-demo")
        .items_start()
        .w_full()
        .max_w(DEMO_W)
        .gap(SPACE.lg)
        .child(live(t, st, cx.is_reduced_motion(), layer))
        .child(searching_toggle(t, st.searching))
        .child(sent(t, st));
    page(
        t,
        "chat-suggestions",
        "Suggestions",
        "Mentions and commands, offered as you type @ or /.",
        vec![section(t, "section-suggest", "Live: / opens commands, @ opens files; arrows move, Enter or Tab picks, Escape closes", demo)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use orcflow_shell::testing::{click, press, runtime_for, shown, type_text};
    use orcflow_shell::views;
    use rune::{Ime, Mods, Runtime};

    /// Enough frames for the list to open and the rows to lay out.
    const SETTLE: usize = 90;
    const FRAME: f32 = 1.0 / 60.0;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(f64::from(FRAME));
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "chat-suggestions"));
        settle(&mut rt);
        rt
    }

    fn state_of(rt: &Runtime<App>) -> &SuggestState {
        rt.state.kernel.slots.try_get(&SUGGEST).expect("the first press filled the slot")
    }

    fn key(rt: &mut Runtime<App>, key: Key) {
        press(rt, key, Mods::default());
        settle(rt);
    }

    fn typed(rt: &mut Runtime<App>, text: &str) {
        for ch in text.chars() {
            type_text(rt, &ch.to_string());
        }
        settle(rt);
    }

    fn field_focused(rt: &Runtime<App>) -> bool {
        rt.elements().into_iter().any(|e| e.key.as_deref() == Some("input") && e.focused)
    }

    /// The field focused and emptied: the first press away from an open list closes it (the
    /// scrim is over the field), so a second one focuses; the draft is then cleared and the
    /// list's keys are the field's again.
    fn fresh(rt: &mut Runtime<App>) {
        for _ in 0..2 {
            if !field_focused(rt) {
                click(rt, "suggest-composer-text");
                settle(rt);
            }
        }
        assert!(field_focused(rt), "the field holds focus");
        rt.update(|s, _| {
            let st = state(s);
            st.edit.clear();
            st.dismissed = false;
            st.active = 0;
        });
        settle(rt);
    }

    fn label_of(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.label)
    }

    fn option(id: &str) -> String {
        format!("suggest-option-{id}")
    }

    fn listbox(rt: &Runtime<App>) -> Option<String> {
        rt.elements().into_iter().find(|e| e.role == "listbox").and_then(|e| e.label)
    }

    const MAIN_RS: &str = "apps/desktop/src/main.rs";

    #[test]
    fn gallery_chat_suggestions_rests_with_a_slash_in_the_draft_and_the_commands_open() {
        let rt = opened();
        assert!(rt.state.kernel.slots.try_get(&SUGGEST).is_none(), "no slot until the first keystroke or press");
        for key in ["suggest-composer", "suggest-composer-text", "suggest-composer-box", "suggest-searching", "suggest-sent-empty"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(listbox(&rt).as_deref(), Some("Commands"));
        for (id, label) in [("clear", "/clear"), ("compact", "/compact"), ("review", "/review"), ("model", "/model")] {
            assert_eq!(label_of(&rt, &option(id)).as_deref(), Some(label), "{id}");
        }
        assert!(rt.accessibility_json().to_string().contains("Clear the conversation"), "the description is read");
        assert!(!shown(&rt, "suggest-searching-line"));
    }

    #[test]
    fn gallery_chat_suggestions_the_start_state_is_a_slash_with_its_caret_after_it() {
        let st = SuggestState::default();
        assert_eq!(st.edit.text, "/");
        let trigger = Trigger::of(&st.edit);
        assert_eq!(trigger.map(|t| (t.kind, t.query)), Some((Kind::Command, String::new())));
        let (_, kept) = st.list().expect("the commands are open");
        assert_eq!(kept.len(), 4, "every command, an empty query keeps all");
    }

    #[test]
    fn gallery_chat_suggestions_a_press_away_from_the_list_closes_it_and_typing_opens_it_again() {
        let mut rt = opened();
        click(&mut rt, "suggest-composer-text");
        settle(&mut rt);
        assert!(state_of(&rt).dismissed, "the press landed outside the list");
        assert!(!shown(&rt, &option("clear")));
        click(&mut rt, "suggest-composer-text");
        typed(&mut rt, "c");
        assert!(!state_of(&rt).dismissed && shown(&rt, &option("clear")), "a character opens it again");
    }

    #[test]
    fn gallery_chat_suggestions_typing_narrows_the_commands_and_the_arrows_loop() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/");
        key(&mut rt, Key::Down);
        assert_eq!(state_of(&rt).active, 1);
        key(&mut rt, Key::Up);
        key(&mut rt, Key::Up);
        assert_eq!(state_of(&rt).active, 3, "up from the first loops to the last");
        key(&mut rt, Key::Down);
        assert_eq!(state_of(&rt).active, 0, "and down from the last to the first");
        typed(&mut rt, "com");
        assert!(shown(&rt, &option("compact")) && !shown(&rt, &option("clear")) && !shown(&rt, &option("review")));
        assert_eq!(state_of(&rt).edit.text, "/com");
    }

    #[test]
    fn gallery_chat_suggestions_enter_picks_the_highlighted_command_into_the_draft_and_sends_nothing() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/");
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!(state_of(&rt).edit.text, "/review ");
        assert!(state_of(&rt).sent.is_empty(), "Enter was the list's");
        assert!(!shown(&rt, &option("review")), "a space after the name closes the list");
        key(&mut rt, Key::Enter);
        assert_eq!(state_of(&rt).sent, ["/review"], "with the list shut Enter sends");
        assert!(state_of(&rt).edit.text.is_empty());
    }

    #[test]
    fn gallery_chat_suggestions_tab_picks_too() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/mo");
        key(&mut rt, Key::Tab);
        assert_eq!(state_of(&rt).edit.text, "/model ");
    }

    #[test]
    fn gallery_chat_suggestions_escape_closes_the_list_and_keeps_the_text() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/c");
        assert!(shown(&rt, &option("clear")));
        key(&mut rt, Key::Escape);
        assert!(state_of(&rt).dismissed && !shown(&rt, &option("clear")));
        assert_eq!(state_of(&rt).edit.text, "/c", "the text is as it was");
        assert!(field_focused(&rt), "and the field keeps its focus");
        typed(&mut rt, "l");
        assert!(shown(&rt, &option("clear")), "typing opens it again");
    }

    #[test]
    fn gallery_chat_suggestions_an_at_sign_opens_files_with_their_folders_and_a_pick_writes_the_name() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "look at @");
        assert_eq!(listbox(&rt).as_deref(), Some("Mentions"));
        for (path, name) in [(MAIN_RS, "main.rs"), ("docs/README.md", "README.md")] {
            assert_eq!(label_of(&rt, &option(path)).as_deref(), Some(name), "a file's row is its name, without a sign");
        }
        assert!(rt.accessibility_json().to_string().contains("crates/orcflow-chat/src/composer"), "its folder is read");
        typed(&mut rt, "ma");
        assert!(shown(&rt, &option(MAIN_RS)) && !shown(&rt, &option("docs/README.md")), "the query narrows the files too");
        key(&mut rt, Key::Enter);
        assert_eq!(state_of(&rt).edit.text, "look at @main.rs ");
        assert!(state_of(&rt).sent.is_empty());
    }

    #[test]
    fn gallery_chat_suggestions_a_press_on_a_row_picks_it_and_the_field_takes_focus_back() {
        let mut rt = opened();
        click(&mut rt, &option("compact"));
        settle(&mut rt);
        assert_eq!(state_of(&rt).edit.text, "/compact ");
        assert!(field_focused(&rt), "focus went back to the field");
        typed(&mut rt, "now");
        assert_eq!(state_of(&rt).edit.text, "/compact now");
    }

    #[test]
    fn gallery_chat_suggestions_hovering_a_row_moves_the_highlight() {
        let mut rt = opened();
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&option("model"))).expect("the model row").rect;
        rt.pointer_move(r[0] + 4.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert_eq!(state_of(&rt).active, 3);
    }

    #[test]
    fn gallery_chat_suggestions_with_no_match_the_list_says_so_and_enter_sends() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/zzz");
        assert!(shown(&rt, "empty") && rt.accessibility_json().to_string().contains("No matches"));
        key(&mut rt, Key::Enter);
        assert_eq!(state_of(&rt).sent, ["/zzz"], "nothing to pick: Enter is the composer's");
    }

    #[test]
    fn gallery_chat_suggestions_the_searching_toggle_adds_a_line_to_the_mentions_only() {
        let mut rt = opened();
        click(&mut rt, "suggest-searching");
        settle(&mut rt);
        assert!(!state_of(&rt).searching && state_of(&rt).dismissed, "the first press only closed the open list");
        click(&mut rt, "suggest-searching");
        settle(&mut rt);
        assert!(state_of(&rt).searching);
        assert_eq!(label_of(&rt, "suggest-searching").as_deref(), Some("Searching: on"));
        assert!(!shown(&rt, &option("\u{1}searching")), "the commands are not searched");
        fresh(&mut rt);
        typed(&mut rt, "@");
        assert!(shown(&rt, &option("\u{1}searching")), "a mention list ends with the Searching line");
        assert_eq!(label_of(&rt, &option("\u{1}searching")).as_deref(), Some("Searching"));
        let before = state_of(&rt).edit.text.clone();
        click(&mut rt, &option("\u{1}searching"));
        assert_eq!(state_of(&rt).edit.text, before, "it cannot be picked");
    }

    #[test]
    fn gallery_chat_suggestions_an_input_methods_keys_do_not_steer_the_list() {
        let mut rt = opened();
        fresh(&mut rt);
        typed(&mut rt, "/");
        rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
        settle(&mut rt);
        assert!(state_of(&rt).edit.is_composing());
        key(&mut rt, Key::Down);
        assert_eq!(state_of(&rt).active, 0, "Down is the input method's");
        assert_eq!(state_of(&rt).edit.text, "/");
    }

    #[test]
    fn gallery_chat_suggestions_the_list_comes_to_rest_with_reduce_motion_on() {
        let mut rt = opened();
        rt.set_system_reduced_motion(true);
        key(&mut rt, Key::Escape);
        let frames = (0..600).position(|_| !rt.frame(f64::from(FRAME)));
        assert!(frames.is_some(), "nothing keeps animating");
        assert!(shown(&rt, &option("clear")), "the list is still there at rest");
    }
}
