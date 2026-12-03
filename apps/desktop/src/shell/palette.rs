//! The command palette, drawn as Desktop's `CommandPaletteView`: a large dialog kept at its top
//! edge, the search field under a magnifying glass, a hairline, then the commands in sections
//! (the app's, then each plugin's), each row its title with what matched in the accent and its
//! shortcut as keycaps. A kernel overlay in the `dialogs` layer; Rune's `modal` traps focus and
//! dismisses it on Escape or a click outside.
//!
//! One row is lit at a time: the arrows, Home and End, and a pointer that moves over a row (not
//! one the list scrolls under) light it, and Enter runs it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use orcflow_i18n::t;
use orcflow_kernel::{OverlayEntry, OverlayEvent, OverlayKind, Slot};
use orcflow_ui::palette::{Elevate as _, Pal, pal};
use orcflow_ui::scroller::{Bar, scroller};
use orcflow_ui::style::{UI, UI_SMALL, field};
use orcflow_ui::widgets::{DialogSize, dialog_window, keycaps, modal};
use rune::{Color, Cx, El, Key, KeyEvent, PointerEvent, Span, Spring, TextEdit, TextStyle, Transition, Tx, col, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::App;
use crate::commands::{self, Cmd};
use crate::settings::search;

pub const ID: &str = "palette";
const SCROLL: &str = "palette-scroll";
/// The search block: 6 above the 28-tall field, then the hairline 6 under it and 2 over the list.
const HEAD_H: f32 = 6.0 + 28.0 + 6.0 + 1.0 + 2.0;
const ROW_H: f32 = 32.0;
/// A section's header: 10 above its 18-tall line and 2 under it.
const HEADER_H: f32 = 30.0;
/// Rows and their header sit 2 apart; a section ends 4 above the next.
const GAP: f32 = 2.0;
const SECTION_PB: f32 = 4.0;
/// The list's foot, under its last row.
const FOOT: f32 = 6.0;
const EMPTY_H: f32 = 120.0;
const HEADER: TextStyle = TextStyle::new(12.0, 440.0).lh(18.0).tracking(0.05);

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
/// word of it does, 2 when the title holds it, 3 when only the id does (a word of [`ID_WORD`]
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
            if !crate::settings::is_open(s) {
                crate::settings::open(s);
            }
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
    let p = pal(crate::settings::dark(s, cx));
    let [win_w, win_h] = dialog_window(cx, s.zoom());
    let size = DialogSize::Large;
    let (w, max_h) = (size.width(win_w), size.height(win_h));
    let list = entries(s);
    let lit = lit_in(st, &list);
    let placeholder = t!("palette.placeholder");

    let mut input = field(&st.query, UI)
        .key("palette-input")
        .single_line()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .color(p.text)
        .placeholder(placeholder, p.text.alpha(p.text.a * 0.5))
        .caret(p.text, p.selection)
        .selection_style(p.field_selection)
        .label(placeholder)
        .on_edit(|s: &mut App| &mut state_mut(s).query);
    // The lit row is the field's active descendant: the arrows keep focus in the field, and a
    // reader says each row they land on.
    if let Some(id) = &lit {
        input = input.active_descendant(format!("palette-row-{id}"));
    }
    let search = row()
        .key("palette-field")
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(6.0)
        .center_y()
        .child(icon(&ic::MAGNIFYING_GLASS, 16.0).color(p.icon_muted))
        .child(input);

    let (results, content_h) = results(p, list, lit.clone(), &st.query.text);
    let scroll_h = content_h.min(max_h - HEAD_H).max(0.0);
    // Rows fade out over the last 24 under the list's foot and the stuck header.
    let viewport = col().role("listbox").label(t!("palette.title")).w_full().h(scroll_h).scroll_fade(rune::ScrollFade::strength(24.0).linear().below_sticky());
    let scroll = scroller(SCROLL).bar(Bar::MenuScroll).build::<App>(p, viewport, results);
    let card = col()
        .key("palette")
        .role("dialog")
        .label(t!("palette.title"))
        .w(w)
        .h(HEAD_H + scroll_h)
        .radius(12.0)
        .fill(p.bg_base)
        .elevate(p.overlay)
        .clip_soft(0.0)
        .transition(Transition::none())
        .motion(Spring::NONE)
        .on_key_preview(key)
        // A press outside closes it; the keys so far end with it (the sequence's own watcher
        // sits behind this modal and doesn't hear that press).
        .modal_tx(true, |s: &mut App, _: &mut Tx| {
            super::sequence::end(s);
            close(s);
        })
        .child(col().key("palette-search").w_full().pt(6.0).px(6.0).child(search))
        .child(rune::hairline(p.border).key("palette-divider").w_full().mt(6.0).mb(2.0))
        .child(scroll);
    modal("palette", p, card, Some(size.top(win_h)))
}

/// One line of the list, as it's built: a section's header, or a row.
enum Line {
    /// The header of the section starting at this entry.
    Header(usize),
    /// Entry `i`, `n`-th of its section's `size`, with the room above and under it.
    Row { i: usize, n: usize, size: usize, above: f32, under: f32 },
}

impl Line {
    /// Its key in the list: a row's is `palette-line-<id>`, its element's `palette-row-<id>`.
    fn key(&self, list: &[Entry]) -> String {
        match *self {
            Line::Header(i) => format!("palette-section-{}", list[i].group),
            Line::Row { i, .. } => format!("palette-line-{}", list[i].id),
        }
    }

    fn height(&self) -> f32 {
        match *self {
            Line::Header(_) => HEADER_H,
            Line::Row { above, under, .. } => above + ROW_H + under,
        }
    }
}

/// The list's lines, in its sections: a header over each unless there's only one, rows 2 apart
/// (and 2 under a header, 4 over a lone section's first), a section's last 4 over the next.
fn lines(list: &[Entry]) -> Vec<Line> {
    let bare = list.iter().all(|e| e.group == list[0].group);
    let mut lines = Vec::with_capacity(list.len() + 8);
    let mut start = 0;
    while start < list.len() {
        let group = &list[start].group;
        let end = list[start..].iter().position(|e| e.group != *group).map_or(list.len(), |n| start + n);
        if !bare {
            lines.push(Line::Header(start));
        }
        let size = end - start;
        for (n, i) in (start..end).enumerate() {
            let above = if n == 0 && bare { 4.0 } else { GAP };
            let under = if i + 1 == end && end != list.len() { SECTION_PB } else { 0.0 };
            lines.push(Line::Row { i, n: n + 1, size, above, under });
        }
        start = end;
    }
    lines
}

/// The list, in its sections, and its height. Only the lines near sight are built (a virtual
/// list), so a palette of hundreds of commands lays out a few dozen rows; the section header
/// over the rows in sight holds the top.
fn results(p: &Pal, list: Vec<Entry>, lit: Option<String>, q: &str) -> (El, f32) {
    if list.is_empty() {
        let empty = col().key("palette-empty").role("status").w_full().h(EMPTY_H).center().child(text(t!("palette.empty")).font(UI).color(p.muted));
        return (col().key("palette-list").w_full().child(empty), EMPTY_H);
    }
    let lines = lines(&list);
    let h = FOOT + lines.iter().map(Line::height).sum::<f32>();
    let keys: Rc<Vec<String>> = Rc::new(lines.iter().map(|l| l.key(&list)).collect());
    let headers: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| matches!(l, Line::Header(_))).map(|(n, _)| n).collect();
    let mut version = DefaultHasher::new();
    keys.hash(&mut version);
    let (list, lines, q, pal) = (Rc::new(list), Rc::new(lines), q.to_owned(), *p);
    let row_keys = keys.clone();
    let out = col()
        .key("palette-list")
        .w_full()
        .px(6.0)
        .pb(FOOT)
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            keys.len(),
            GAP + ROW_H,
            move |_: &App, n| row_keys[n].clone().into(),
            move |s: &App, n| match lines[n] {
                // For a reader each row says its place in its section; the header is only a picture.
                Line::Header(i) => row()
                    .w_full()
                    .h(HEADER_H)
                    .pt(10.0)
                    .pb(2.0)
                    .px(8.0)
                    .fill(pal.bg_base)
                    .sticky_top(0.0)
                    .a11y_hidden()
                    .child(text(list[i].header.clone()).font(HEADER).color(pal.faint)),
                Line::Row { i, n, size, above, under } => {
                    let e = &list[i];
                    col().w_full().pt(above).pb(under).child(memo_row(s, &pal, e, lit.as_deref() == Some(e.id.as_str()), &q, (n, size)))
                }
            },
        )
        .virtual_rows_version(version.finish())
        .virtual_sticky_headers(headers);
    (out, h)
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

fn spans(title: &str, q: &str, accent: Color) -> Vec<Span> {
    marks(title, q).into_iter().map(|(a, b)| Span::new(a, b).color(accent)).collect()
}

/// A row is rebuilt only when what it draws changes: not the query, only what matched of it.
fn memo_row(s: &App, p: &Pal, e: &Entry, lit: bool, q: &str, place: (usize, usize)) -> El {
    let caps = match &e.action {
        Action::Command(c) => caps(s, c),
        Action::Setting(_) => Vec::new(),
    };
    let marks = marks(&e.title, q);
    let mut v = DefaultHasher::new();
    (&e.id, &e.title, &e.place, lit, place, &caps, &marks, p.theme, p.generation, p.dark, p.forced, orcflow_i18n::locale().id()).hash(&mut v);
    // The memo's id is the row's key.
    rune::memo(format!("palette-row-{}", e.id), v.finish(), || entry_row(p, e, lit, q, &caps).position_in_set(place.0, place.1))
}

/// A row: 32 tall, 8 and 6 in, 6 pt corners, the hover overlay while lit (an edge too in a
/// contrast theme, where a wash alone may be lost), its title and at its end its keycaps, or
/// where a setting is.
fn entry_row(p: &Pal, e: &Entry, lit: bool, q: &str, caps: &[String]) -> El {
    let (id, press) = (e.id.clone(), e.id.clone());
    let title = text(e.title.clone()).font(UI).color(p.text).spans(spans(&e.title, q, p.accent)).truncate_fade().grow(1.0).shrink().min_w(0.0);
    let keys = (!caps.is_empty()).then(|| keycaps(p, caps));
    let place = e.place.clone().map(|w| text(w).key("place").font(UI_SMALL).color(p.muted));
    row()
        .role("option")
        .label(e.title.clone())
        .focus_selected(lit)
        .w_full()
        .h(ROW_H)
        .pl(8.0)
        .pr(6.0)
        .gap(8.0)
        .radius(6.0)
        .center_y()
        .fill(if lit { p.hover } else { Color::TRANSPARENT })
        .border(if lit && p.forced { 2.0 } else { 0.0 }, p.text)
        .transition(Transition::none())
        .motion(Spring::NONE)
        .on_pointer_move_local(move |s: &mut App, ev: PointerEvent, tx: &mut Tx| point(s, &id, ev, tx))
        .on_press_tx(move |s: &mut App, tx: &mut Tx| run(s, &press, tx))
        .child(title)
        .children(keys)
        .children(place)
}
