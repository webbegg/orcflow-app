//! Settings › Shortcuts: every command with its shortcut. Pressing one records the next key:
//! Escape stops, Backspace or Delete alone unbinds, a chord another command has is refused with
//! a toast naming it, any other becomes the command's. "Reset to defaults" clears every change.
//!
//! One chord per command (the reference allows sequences of up to four; not yet needed here).

use orcflow_i18n::t;
use orcflow_ui::palette::Pal;
use orcflow_ui::style::{HOVER_FADE, UI, UI_MED};
use rune::{Chord, Color, El, Key, KeyEvent, Tx, row, text};

use super::widgets::{page, section};
use super::{Page, state, state_mut};
use crate::App;
use crate::commands::{self, Cmd};
use crate::keymap;
use crate::shell::toast;

/// Recording a shortcut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Capture {
    #[default]
    Idle,
    /// The next chord becomes this command's shortcut.
    Recording(&'static str),
}

pub enum Event {
    /// A row's shortcut button.
    Toggle(&'static str),
    Escape,
    /// Backspace or Delete with no modifier.
    Backspace,
    /// A chord, with the command that already has it.
    Stroke(Chord, Option<&'static str>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Bind(&'static str, String),
    Conflict(&'static str),
}

impl Capture {
    pub fn recording(self) -> Option<&'static str> {
        match self {
            Capture::Recording(id) => Some(id),
            Capture::Idle => None,
        }
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match (event, self.recording()) {
            (Event::Toggle(id), Some(now)) if now == id => *self = Capture::Idle,
            (Event::Toggle(id), _) => *self = Capture::Recording(id),
            (_, None) => {}
            (Event::Escape, Some(_)) => *self = Capture::Idle,
            (Event::Backspace, Some(id)) => {
                *self = Capture::Idle;
                return vec![Effect::Bind(id, "none".into())];
            }
            (Event::Stroke(_, Some(owner)), Some(_)) => return vec![Effect::Conflict(owner)],
            (Event::Stroke(chord, None), Some(id)) => {
                *self = Capture::Idle;
                return vec![Effect::Bind(id, chord.to_string())];
            }
        }
        Vec::new()
    }
}

fn dispatch(s: &mut App, event: Event) {
    let effects = state_mut(s).capture.step(event);
    for effect in effects {
        match effect {
            Effect::Bind(id, spec) => {
                let default = commands::get(s, id).and_then(|c| c.default).map(|kb| kb.spec_on(rune::KeyPlatform::current()));
                s.change_settings(|p| {
                    // Recording the default again is no override.
                    if default.as_deref() == Some(spec.as_str()) {
                        p.keybinds.remove(id);
                    } else {
                        p.keybinds.insert(id.to_owned(), spec);
                    }
                });
            }
            Effect::Conflict(owner) => {
                let title = commands::get(s, owner).map_or_else(|| owner.to_owned(), |c| c.title);
                let body = t!("settings.shortcuts.taken.desc").replace("{command}", &title);
                toast::notify(s, t!("settings.shortcuts.taken"), body);
            }
        }
    }
}

/// The settings overlay's key handler: a recording takes every key, before window shortcuts
/// and before Escape closes settings.
pub fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let st = state(s);
    if !st.open || st.page != Page::Shortcuts || st.capture.recording().is_none() {
        return false;
    }
    let id = st.capture.recording().unwrap_or_default();
    tx.instant();
    let bare = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.shift || ev.mods.logo);
    let event = match &ev.key {
        Key::Escape => Event::Escape,
        Key::Backspace | Key::Delete if bare => Event::Backspace,
        _ => match keymap::chord_of(ev) {
            Some(chord) => Event::Stroke(chord, keymap::clash(s, id, chord)),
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

pub fn view(s: &App, p: &Pal) -> El {
    let capture = state(s).capture;
    let rows: Vec<El> = commands::all(s).iter().map(|c| shortcut_row(s, p, c, capture.recording() == Some(c.id))).collect();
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
        vec![row().w_full().justify_end().child(reset), section(p, "shortcuts-list", None, rows)],
    )
}

fn shortcut_row(s: &App, p: &Pal, c: &Cmd, recording: bool) -> El {
    let id = c.id;
    let label = keymap::label(s, c);
    let (shown, ink) = if recording {
        (t!("settings.shortcuts.recording").to_owned(), p.text)
    } else if label.is_empty() {
        (t!("settings.shortcuts.unassigned").to_owned(), p.muted)
    } else {
        (label, p.text)
    };
    let keys = row()
        .key(format!("shortcut-{id}-keys"))
        .role("button")
        .label(c.title.clone())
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
        .child(text(shown).font(UI_MED).color(ink));
    let key = format!("shortcut-{id}");
    let mark = super::search::reveal_mark(p, &key, 12.0);
    row()
        .key(key)
        .w_full()
        .py(10.0)
        .gap(16.0)
        .center_y()
        .children(mark)
        .child(text(c.title.clone()).font(UI).color(p.text).grow(1.0).truncate())
        .child(keys)
}
