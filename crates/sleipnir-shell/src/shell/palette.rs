//! The command palette, as Desktop's `CommandPaletteView`: a large dialog kept at its top
//! edge, the search field under a magnifying glass, a hairline, then the commands in sections
//! (the app's, then each plugin's), each row its title with what matched in the accent and its
//! shortcut as keycaps. A kernel overlay in the `dialogs` layer; Rune's `modal` traps focus and
//! dismisses it on Escape or a click outside.
//!
//! The library's [`CommandPalette`] draws it; what stays here is the state, the ranking (which
//! commands match, in what order, which letters), the keys and what a row runs.
//!
//! One row is lit at a time: the arrows, Home and End, and a pointer that moves over a row (not
//! one the list scrolls under) light it, and Enter runs it.

use rune::{Cx, El, Key, KeyEvent, PointerEvent, TextEdit, Tx};
use sleipnir_i18n::t;
use sleipnir_kernel::{OverlayEntry, OverlayEvent, OverlayKind, Slot};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::overlay::palette::{CommandPalette, PaletteItem, PaletteRow, search_input};
use sleipnir_ui::palette::pal;
use sleipnir_ui::widgets::dialog_window;

use crate::App;
use crate::commands::{self, Cmd};
use crate::settings::search;

pub const ID: &str = "palette";
const SCROLL: &str = "palette-scroll";

#[derive(Default)]
pub struct Palette {
    pub open: bool,
    pub query: TextEdit,
    /// The row lit, and the query it was lit under: typing lights the first row again.
    lit: Option<String>,
    lit_for: String,
    /// Where the pointer last lit a row from: only a pointer that moves lights one, not a list
    /// that scrolls under it.
    pointer: Option<[f32; 2]>,
}

pub static PALETTE: Slot<Palette> = Slot::new();

fn state(s: &App) -> &Palette {
    s.kernel.slots.get(&PALETTE)
}

fn state_mut(s: &mut App) -> &mut Palette {
    s.kernel.slots.get_mut(&PALETTE)
}

/// What a row does.
pub enum Action {
    Command(Cmd),
    /// Opens settings on what settings search found.
    Setting(search::Entry),
}

/// A command or a setting as the palette lists it.
pub struct Entry {
    /// The command's id, or `setting:` and the search entry's; the row's key follows it.
    pub id: String,
    pub action: Action,
    /// Its section: "recent", "app", the plugin's id, or "settings".
    group: String,
    /// The section's header.
    header: String,
    /// Its title as the row shows it: a plugin's without its name in front, which the header shows.
    title: String,
    /// Where a setting is ("Appearance"), muted at the row's end.
    place: Option<String>,
}

/// How many settings a query lists, under the commands.
const SETTINGS_SHOWN: usize = 5;

/// The shortest word that finds a command by its id: a letter or two of "zoom.reset" would list
/// "Actual size" with nothing in it to show why.
const ID_WORD: usize = 3;

/// Where `w` best matches the lowercase `title`, and how well: 0 at its start, 1 at a word's
/// start, 2 inside a word.
fn best_match(title: &str, w: &str) -> Option<(usize, u8)> {
    if title.starts_with(w) {
        return Some((0, 0));
    }
    let at_word = title.match_indices(w).find(|&(at, _)| word_start(title, at));
    at_word.map(|(at, _)| (at, 1)).or_else(|| title.find(w).map(|at| (at, 2)))
}

fn word_start(title: &str, at: usize) -> bool {
    title[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric())
}

/// Where `w`'s letters fall in the lowercase `title`, in order, the first at a word's start
/// ("tgsb" in "toggle sidebar"): byte offsets, one a letter. A first letter inside a word would
/// let nearly any pair of letters match.
fn letters_in_order(title: &str, w: &str) -> Option<Vec<usize>> {
    let mut letters = w.chars();
    let first = letters.next()?;
    let rest: Vec<char> = letters.collect();
    title.char_indices().filter(|&(at, c)| c == first && word_start(title, at)).find_map(|(at, _)| {
        let mut after = title[at + first.len_utf8()..].char_indices().map(|(i, c)| (at + first.len_utf8() + i, c));
        let tail: Option<Vec<usize>> = rest.iter().map(|&want| after.find(|&(_, c)| c == want).map(|(i, _)| i)).collect();
        Some(std::iter::once(at).chain(tail?).collect())
    })
}

/// How well `query` matches `title` or `id`, best first: 0 when the title starts with it, 1 when a
/// word of it does, 2 when the title holds it, 3 when only the id does (a word of `ID_WORD`
/// letters or more), 4 when the title has its letters in order from a word's start. `None`
/// unless every whitespace-separated word of `query` matches; ignores case.
pub fn rank(query: &str, title: &str, id: &str) -> Option<u8> {
    let (title, id) = (title.to_lowercase(), id.to_lowercase());
    query.split_whitespace().map(str::to_lowercase).try_fold(0, |worst, w| {
        let r = match best_match(&title, &w) {
            Some((_, r)) => r,
            None if w.chars().count() >= ID_WORD && id.contains(&w) => 3,
            None if letters_in_order(&title, &w).is_some() => 4,
            None => return None,
        };
        Some(worst.max(r))
    })
}

/// Whether every whitespace-separated word of `query` is in `title` or `id`, ignoring case.
pub fn matches(query: &str, title: &str, id: &str) -> bool {
    rank(query, title, id).is_some()
}

/// How many commands run from the palette it remembers.
pub const RECENT: usize = 5;

/// The commands the palette lists for the current query, in palette order: sections in their
/// best match's order (the app's first on a tie), and in each the best matches first, the most
/// recently run first among equals. Without a query, the recently run lead in a section of their
/// own.
pub fn entries(s: &App) -> Vec<Entry> {
    let query = &state(s).query.text;
    let recent = &s.settings.recent_commands;
    let recency = |id: &str| recent.iter().position(|r| r == id).unwrap_or(usize::MAX);
    let bare = query.trim().is_empty();
    let mut groups: Vec<String> = if bare { vec!["recent".to_owned()] } else { Vec::new() };
    let mut ranked: Vec<(usize, u8, usize, Entry)> = commands::all(s)
        .into_iter()
        .filter(|c| c.enabled && !c.hidden)
        .filter_map(|c| {
            let r = rank(query, &c.title, c.id)?;
            let (group, header, title) = match &c.plugin {
                _ if bare && recency(c.id) != usize::MAX => ("recent".to_owned(), t!("palette.group.recent").to_owned(), c.title.clone()),
                Some((id, name)) => {
                    let short = c.title.strip_prefix(name.as_str()).and_then(|t| t.strip_prefix(':')).map(str::trim).filter(|t| !t.is_empty());
                    (id.clone(), name.clone(), short.unwrap_or(&c.title).to_owned())
                }
                None => ("app".to_owned(), t!("palette.group.app").to_owned(), c.title.clone()),
            };
            let g = groups.iter().position(|x| *x == group).unwrap_or_else(|| {
                groups.push(group.clone());
                groups.len() - 1
            });
            Some((g, r, recency(c.id), Entry { id: c.id.to_owned(), action: Action::Command(c), group, header, title, place: None }))
        })
        .collect();
    let best: Vec<u8> = (0..groups.len()).map(|g| ranked.iter().filter(|e| e.0 == g).map(|e| e.1).min().unwrap_or(u8::MAX)).collect();
    ranked.sort_by_key(|(g, r, age, _)| (best[*g], *g, *r, *age));
    let mut list: Vec<Entry> = ranked.into_iter().map(|(.., e)| e).collect();
    if !bare {
        list.extend(settings(s, query));
    }
    list
}

/// The settings and pages `query` finds, as rows of the "Settings" section, best first: ranked
/// as commands are, by title with the keywords standing in for an id, but never by letters in
/// order, which under the commands would list half of them for two letters. Not settings
/// search's shortcuts, which the commands above already are.
fn settings(s: &App, query: &str) -> impl Iterator<Item = Entry> {
    let mut found: Vec<(u8, search::Entry)> = search::index(s)
        .into_iter()
        .filter(|e| !e.id.starts_with("shortcut:"))
        .filter_map(|e| Some((rank(query, &e.title, e.keywords).filter(|&r| r < 4)?, e)))
        .collect();
    found.sort_by_key(|(r, _)| *r);
    found.into_iter().take(SETTINGS_SHOWN).map(|(_, e)| Entry {
        id: format!("setting:{}", e.id),
        group: "settings".to_owned(),
        header: t!("palette.group.settings").to_owned(),
        title: e.title.clone(),
        place: (!e.top).then(|| e.where_.clone()),
        action: Action::Setting(e),
    })
}

/// Notes `id` as the newest command run from the palette.
fn remember(s: &mut App, id: &str) {
    s.change_settings(|p| {
        p.recent_commands.retain(|r| r != id);
        p.recent_commands.insert(0, id.to_owned());
        p.recent_commands.truncate(RECENT);
    });
}

/// The row lit: the one the keys or the pointer lit under this query, else the first.
pub fn lit(s: &App) -> Option<String> {
    lit_in(state(s), &entries(s))
}

fn lit_in(st: &Palette, list: &[Entry]) -> Option<String> {
    let kept = st.lit.as_ref().filter(|id| st.lit_for == st.query.text && list.iter().any(|e| e.id == **id));
    kept.or_else(|| list.first().map(|e| &e.id)).cloned()
}

fn light(s: &mut App, id: String) {
    let st = state_mut(s);
    st.lit = Some(id);
    st.lit_for = st.query.text.clone();
}

/// Opens the palette, empty, and focuses its field.
pub fn open(s: &mut App, tx: &mut Tx) {
    show(s);
    tx.focus("palette-input", false);
}

/// Opens the palette, empty, without moving focus.
pub fn show(s: &mut App) {
    *state_mut(s) = Palette { open: true, ..Palette::default() };
    s.kernel.step_overlay(OverlayEvent::Push(OverlayEntry::new(ID, OverlayKind::Dialog)));
}

pub fn close(s: &mut App) {
    state_mut(s).open = false;
    s.kernel.step_overlay(OverlayEvent::Close(ID));
}

/// Runs row `id`: its command, or settings opened on its setting.
fn run(s: &mut App, id: &str, tx: &mut Tx) {
    let Some(e) = entries(s).into_iter().find(|e| e.id == id) else { return };
    close(s);
    match e.action {
        Action::Command(c) => {
            remember(s, c.id);
            commands::run(s, c.id, tx);
        }
        Action::Setting(found) => {
            crate::settings::show(s, tx);
            search::open(s, &found, tx);
        }
    }
}

/// Where a key moves the light.
#[derive(Clone, Copy)]
enum Move {
    Next,
    Previous,
    First,
    Last,
    NextSection,
    PreviousSection,
}

fn move_for(ev: &KeyEvent) -> Option<Move> {
    if ev.mods.shift || ev.mods.ctrl {
        return None;
    }
    let section = ev.mods.cmd || ev.mods.alt;
    match ev.key {
        Key::Down => Some(if section { Move::NextSection } else { Move::Next }),
        Key::Up => Some(if section { Move::PreviousSection } else { Move::Previous }),
        Key::Home if !section => Some(Move::First),
        Key::End if !section => Some(Move::Last),
        _ => None,
    }
}

/// The row a move from row `at` lands on, given each row's section; a section move lands on a
/// section's first row, and up goes to the start of the current section first.
fn target(groups: &[&str], at: usize, mv: Move) -> Option<usize> {
    let n = groups.len();
    if n == 0 {
        return None;
    }
    let at = at.min(n - 1);
    let start = |i: usize| (0..=i).rev().find(|&j| j == 0 || groups[j - 1] != groups[j]).unwrap_or(0);
    Some(match mv {
        Move::First => 0,
        Move::Last => n - 1,
        Move::Next => (at + 1) % n,
        Move::Previous => (at + n - 1) % n,
        Move::NextSection => (start(at) + 1..n).find(|&i| groups[i] != groups[start(at)]).unwrap_or(0),
        Move::PreviousSection => match start(at) {
            here if at > here => here,
            0 => start(n - 1),
            here => start(here - 1),
        },
    })
}

fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if state(s).query.is_composing() {
        return false;
    }
    let list = entries(s);
    let lit = lit_in(state(s), &list);
    if let Some(mv) = move_for(ev) {
        let at = list.iter().position(|e| Some(&e.id) == lit.as_ref()).unwrap_or(0);
        let groups: Vec<&str> = list.iter().map(|e| e.group.as_str()).collect();
        if let Some(i) = target(&groups, at, mv) {
            let id = list[i].id.clone();
            tx.instant();
            if i == 0 {
                tx.scroll_to_y(SCROLL, 0.0);
            } else {
                // By its line's key: a row out of sight isn't built.
                tx.scroll_into_view_in(SCROLL, format!("palette-line-{id}"));
            }
            light(s, id);
        }
        return true;
    }
    if ev.key == Key::Enter && !ev.mods.shift {
        if let Some(id) = lit {
            run(s, &id, tx);
        }
        return true;
    }
    false
}

/// A pointer moving over row `id` lights it; one that hasn't moved (the list scrolled under it)
/// leaves the light where the keys put it.
fn point(s: &mut App, id: &str, ev: PointerEvent, tx: &mut Tx) {
    let at = [ev.window_x, ev.window_y];
    let moved = state_mut(s).pointer.replace(at) != Some(at);
    if !moved || lit(s).as_deref() == Some(id) {
        return tx.live_only();
    }
    tx.instant();
    light(s, id.to_owned());
}

/// The overlay's render: nothing while closed.
pub fn render(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    let st = state(s);
    if !st.open {
        return Vec::new();
    }
    let t = Theme::of(pal(crate::settings::dark(s, cx)), cx);
    let list = entries(s);
    let lit = lit_in(st, &list);
    let items = list.iter().map(|e| PaletteItem::new(e.id.clone(), e.group.clone(), e.header.clone())).collect();
    let (query, list) = (st.query.text.clone(), list);
    let input = search_input(t, &st.query, t!("palette.placeholder")).on_edit(|s: &mut App| &mut state_mut(s).query);
    let mut layer = Vec::new();
    CommandPalette::new(ID)
        .input(input)
        .rows(items, move |s: &App, i| line(s, &list[i], &query))
        .lit(lit)
        .label(t!("palette.title"))
        .empty(t!("palette.empty"))
        .window(dialog_window(cx, s.zoom()))
        .on_pick(|s: &mut App, id: &str, tx: &mut Tx| run(s, id, tx))
        .on_point(point)
        .on_key(key)
        // A press outside closes it; the keys so far end with it (the sequence's own watcher
        // sits behind this modal and doesn't hear that press).
        .on_close(|s: &mut App, _: &mut Tx| {
            super::sequence::end(s);
            close(s);
        })
        .build(t, &mut layer);
    layer
}

/// What row `e` draws under `query`: its title with what matched, its shortcut's keycaps or
/// where a setting is.
fn line(s: &App, e: &Entry, query: &str) -> PaletteRow {
    let caps = match &e.action {
        Action::Command(c) => caps(s, c),
        Action::Setting(_) => Vec::new(),
    };
    let row = PaletteRow::new(e.title.clone()).marks(marks(&e.title, query)).caps(caps);
    match &e.place {
        Some(place) => row.place(place.clone()),
        None => row,
    }
}

/// The keycaps of `c`'s shortcut here, if it has one.
fn caps(s: &App, c: &Cmd) -> Vec<String> {
    let sc = crate::keymap::effective(s, c);
    sc.and_then(|sc| sc.first().map(crate::keymap::caps)).unwrap_or_default()
}

/// Where each query word matched `title` as [`rank`] ranked it (at a word's start before inside
/// one, else each of its letters in order), as byte ranges in order, none overlapping. None where
/// lowering the title moves its bytes.
pub fn marks(title: &str, q: &str) -> Vec<(usize, usize)> {
    let lower = title.to_lowercase();
    if lower.len() != title.len() {
        return Vec::new();
    }
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for w in q.split_whitespace().map(str::to_lowercase) {
        let found = match best_match(&lower, &w) {
            Some((at, _)) => vec![(at, at + w.len())],
            None => letters_in_order(&lower, &w)
                .unwrap_or_default()
                .into_iter()
                .map(|at| (at, at + lower[at..].chars().next().map_or(0, char::len_utf8)))
                .collect(),
        };
        for m in found {
            if !marks.iter().any(|&(a, b)| m.0 < b && a < m.1) {
                marks.push(m);
            }
        }
    }
    marks.sort_unstable();
    marks
}
