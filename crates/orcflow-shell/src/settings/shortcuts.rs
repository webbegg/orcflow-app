//! Settings › Shortcuts: the leader key, then every command with its shortcut. Pressing one
//! records the next key: Escape stops, Backspace or Delete alone unbinds, a shortcut that clashes
//! with another command's is refused with a toast naming it, any other becomes the command's.
//! The leader waits for the key after it ("leader b"), and Backspace then takes it back.
//! "Reset to defaults" clears every command's change; the leader stays.

use orcflow_i18n::t;
use orcflow_ui::palette::Pal;
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED, UI_SMALL};
use rune::{Chord, Color, El, Key, KeyEvent, KeyPlatform, Tx, col, row, text};

use orcflow_settings::KeyHints;

use super::widgets::{page, section, select, setting};
use super::{Page, state, state_mut};
use crate::App;
use crate::commands::{self, Cmd};
use crate::keymap;
use crate::shell::toast;

/// The leader key's row, recorded as the commands' are.
pub const LEADER_ROW: &str = "leader-key";

/// Recording a shortcut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Capture {
    #[default]
    Idle,
    /// The next key becomes row `id`'s shortcut, after `prefix`: the leader, once pressed.
    Recording { id: &'static str, prefix: Vec<Chord> },
}

pub enum Event {
    /// A row's shortcut button.
    Toggle(&'static str),
    Escape,
    /// Backspace or Delete with no modifier.
    Backspace,
    /// A key: whether it is the leader, and the command the shortcut would clash with.
    Stroke {
        chord: Chord,
        leader: bool,
        owner: Option<&'static str>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    /// Row `id`'s shortcut is these keys in turn; none unbinds it.
    Bind(&'static str, Vec<Chord>),
    Conflict(&'static str),
}

impl Capture {
    pub fn recording(&self) -> Option<&'static str> {
        match self {
            Capture::Recording { id, .. } => Some(id),
            Capture::Idle => None,
        }
    }

    /// The keys recorded so far.
    pub fn prefix(&self) -> &[Chord] {
        match self {
            Capture::Recording { prefix, .. } => prefix,
            Capture::Idle => &[],
        }
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        let Some(id) = self.recording() else {
            if let Event::Toggle(id) = event {
                *self = Capture::Recording { id, prefix: Vec::new() };
            }
            return Vec::new();
        };
        let mut keys = self.prefix().to_vec();
        match event {
            Event::Toggle(row) if row == id => *self = Capture::Idle,
            Event::Toggle(row) => *self = Capture::Recording { id: row, prefix: Vec::new() },
            Event::Escape => *self = Capture::Idle,
            Event::Backspace if keys.pop().is_some() => *self = Capture::Recording { id, prefix: keys },
            Event::Backspace => {
                *self = Capture::Idle;
                return vec![Effect::Bind(id, Vec::new())];
            }
            Event::Stroke { chord, leader: true, .. } if keys.is_empty() && id != LEADER_ROW => {
                *self = Capture::Recording { id, prefix: vec![chord] };
            }
            Event::Stroke { owner: Some(owner), .. } => return vec![Effect::Conflict(owner)],
            Event::Stroke { chord, owner: None, .. } => {
                *self = Capture::Idle;
                keys.push(chord);
                return vec![Effect::Bind(id, keys)];
            }
        }
        Vec::new()
    }
}

fn dispatch(s: &mut App, event: Event) {
    let effects = state_mut(s).capture.step(event);
    for effect in effects {
        match effect {
            Effect::Bind(LEADER_ROW, keys) => {
                if let [key] = keys.as_slice() {
                    let spec = key.to_string();
                    s.change_settings(|p| p.leader_key = spec);
                }
            }
            Effect::Bind(id, keys) => {
                let spec = if keys.is_empty() { "none".to_owned() } else { keymap::spec_of(&keys, keymap::leader(s)) };
                let default = commands::get(s, id).and_then(|c| keymap::default_of(s, &c));
                // Recording the default's first alternative again is no override.
                let same = !keys.is_empty() && default.is_some_and(|d| d.first() == Some(keys.as_slice()));
                s.change_settings(|p| {
                    if same {
                        p.keybinds.remove(id);
                    } else {
                        p.keybinds.insert(id.to_owned(), spec);
                    }
                });
            }
            Effect::Conflict(owner) => {
                let title = commands::get(s, owner).map_or_else(|| owner.to_owned(), |c| c.title);
                let body = t!("settings.shortcuts.taken.desc").replace("{command}", &title);
                toast::show(s, toast::Notice::new(t!("settings.shortcuts.taken")).body(body).kind(toast::Kind::Warning));
            }
        }
    }
}

/// The settings overlay's key handler: a recording takes every key, before window shortcuts
/// and before Escape closes settings.
pub fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let st = state(s);
    let Some(id) = st.capture.recording().filter(|_| super::here(s) && st.page == Page::Shortcuts) else {
        return false;
    };
    let prefix = st.capture.prefix().to_vec();
    tx.instant();
    let bare = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.shift || ev.mods.logo);
    let event = match &ev.key {
        Key::Escape => Event::Escape,
        Key::Backspace | Key::Delete if bare => Event::Backspace,
        _ => match keymap::chord_of(ev) {
            // A leader a text field would type: keep listening.
            Some(chord) if id == LEADER_ROW && !keymap::can_lead(&chord) => return true,
            Some(chord) => {
                let leader = chord.same_keys(&keymap::leader(s), KeyPlatform::current());
                let owner = match id {
                    // The leader again changes nothing; another must start no command's shortcut.
                    LEADER_ROW if leader => None,
                    LEADER_ROW => keymap::clash(s, id, &[chord]),
                    // (The leader alone waits for the key after it: `Capture::step` ignores this.)
                    _ => keymap::clash(s, id, &[prefix.as_slice(), &[chord]].concat()),
                };
                Event::Stroke { chord, leader, owner }
            }
            // A modifier alone, or a key no shortcut can name: keep listening.
            None => return true,
        },
    };
    dispatch(s, event);
    true
}

fn reset(s: &mut App) {
    state_mut(s).capture = Capture::Idle;
    s.change_settings(|p| p.keybinds.clear());
}

/// What a recording button says: the keys so far and "…" once the leader is in, else "Press
/// keys…".
fn recording_text(capture: &Capture) -> String {
    match capture.prefix() {
        [] => t!("settings.shortcuts.recording").to_owned(),
        keys => format!("{} …", keymap::label(keys)),
    }
}

/// A spot in the window, as the key hints' and the toasts' selects name it.
pub(super) fn corner_label(h: KeyHints) -> &'static str {
    match h {
        KeyHints::BottomRight => t!("settings.key_hints.bottom_right"),
        KeyHints::BottomCenter => t!("settings.key_hints.bottom_center"),
        KeyHints::BottomLeft => t!("settings.key_hints.bottom_left"),
        KeyHints::TopRight => t!("settings.key_hints.top_right"),
        KeyHints::TopLeft => t!("settings.key_hints.top_left"),
    }
}

fn pick_hints(s: &mut App, id: &str, _: &mut Tx) {
    s.change_settings(|p| p.key_hints = KeyHints::parse(Some(id)));
}

pub fn view(s: &App, p: &Pal, layer: &mut Vec<El>) -> El {
    let capture = &state(s).capture;
    let rows: Vec<El> = commands::all(s).iter().map(|c| shortcut_row(s, p, c, capture)).collect();
    let leading = capture.recording() == Some(LEADER_ROW);
    let lead_label = if leading { recording_text(capture) } else { keymap::leader(s).label() };
    let title = t!("settings.shortcuts.leader");
    let lead_keys = keys_button(p, &format!("setting-{LEADER_ROW}-keys"), title, lead_label, p.text, leading, LEADER_ROW);
    let lead_row = setting(p, LEADER_ROW, title, t!("settings.shortcuts.leader.desc"), lead_keys);
    let spots = KeyHints::ALL.iter().map(|h| (h.name().to_owned(), corner_label(*h).to_owned())).collect();
    let where_ = select(s, p, "settings-key-hints", t!("settings.key_hints"), spots, s.settings.key_hints.name(), pick_hints, layer);
    let hints_row = setting(p, "key-hints", t!("settings.key_hints"), t!("settings.key_hints.desc"), where_);
    let reset = row()
        .key("shortcuts-reset")
        .role("button")
        .focusable(true)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .border(1.0, p.border_muted)
        .hover(p.hover)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            reset(s);
        })
        .child(text(t!("settings.shortcuts.reset")).font(UI).color(p.text));
    page(
        p,
        "settings-shortcuts",
        t!("settings.shortcuts"),
        t!("settings.shortcuts.desc"),
        vec![
            section(p, "shortcuts-leader", None, vec![lead_row, hints_row]),
            row().w_full().justify_end().child(reset),
            section(p, "shortcuts-list", None, rows),
        ],
    )
}

fn shortcut_row(s: &App, p: &Pal, c: &Cmd, capture: &Capture) -> El {
    let id = c.id;
    let recording = capture.recording() == Some(id);
    let label = keymap::label_of(s, c);
    // A plugin's shortcut the app's (or the user's) took: it does nothing, so say whose it is.
    let gave_way = keymap::gives_way_to(s, c).filter(|_| !recording);
    let (shown, ink) = if recording {
        (recording_text(capture), p.text)
    } else if label.is_empty() {
        (t!("settings.shortcuts.unassigned").to_owned(), p.muted)
    } else if gave_way.is_some() {
        (label, p.muted)
    } else {
        (label, p.text)
    };
    let keys = keys_button(p, &format!("shortcut-{id}-keys"), &c.title, shown, ink, recording, id);
    let key = format!("shortcut-{id}");
    let mark = super::search::reveal_mark(p, &key, 12.0);
    let note = gave_way.map(|owner| {
        let owner = commands::get(s, owner).map_or_else(|| owner.to_owned(), |o| o.title);
        let body = t!("settings.shortcuts.gave_way").replace("{command}", &owner);
        text(body).key(format!("shortcut-{id}-clash")).font(UI_SMALL).color(p.warning_text).truncate()
    });
    let name = col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(text(c.title.clone()).font(UI).color(p.text).truncate()).children(note);
    row().key(key).w_full().py(10.0).gap(16.0).center_y().children(mark).child(name).child(keys)
}

/// A row's shortcut button: what it is, or what it has recorded so far, outlined, while it
/// records.
fn keys_button(p: &Pal, key: &str, title: &str, shown: String, ink: Color, recording: bool, id: &'static str) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(title.to_owned())
        .focusable(true)
        .h(28.0)
        .min_w(96.0)
        .px(10.0)
        .radius(6.0)
        .center()
        .fill(if recording { p.layer3 } else { p.layer2 })
        .border(1.0, if recording { p.text } else { Color::TRANSPARENT })
        .hover(p.layer3)
        .hover_motion(HOVER_FADE, HOVER_FADE)
        .on_press_tx(move |s: &mut App, tx: &mut Tx| {
            tx.instant();
            dispatch(s, Event::Toggle(id));
        })
        .child(text(shown).font(UI_MED).color(ink))
}
