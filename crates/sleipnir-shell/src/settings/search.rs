//! Settings search: the rail's field finds pages, every row of the app's pages, every command's
//! shortcut, the installed plugins and the pages plugins added. While it holds a query its
//! results take the page list's place, grouped into Pages and Settings. Opening one shows its
//! page, scrolls its row to the middle, focuses its control and lights it, then fades it over
//! 1.8 s; the results stay beside the page. `mod+f` (`settings.search`) focuses the field;
//! Escape on the control goes back to the field, Escape there clears it, and only then leaves
//! Settings.
//!
//! A row the search can reveal is keyed `setting-<key>` (or `shortcut-<id>`) and draws
//! [`reveal_mark`] as its first child.

use std::cell::RefCell;

use rune::{El, Key, KeyEvent, TextEdit, Tx, el};
use sleipnir_i18n::{Key as I18nKey, key, t};
use sleipnir_ui::palette::Pal;

use super::{Page, state, state_mut};
use crate::App;

mod view;

pub use view::{field, results};

/// How many results show before "Narrow your search".
const SHOWN: usize = 60;
/// How long a revealed row stays lit before its fade starts, and how long the fade takes.
const LIT_S: f64 = 0.05;
const FADE_S: f64 = 1.8;

/// One thing settings search finds.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub description: String,
    pub keywords: &'static str,
    /// Where it is, as its result names it: "Appearance".
    pub where_: String,
    pub page: Page,
    /// The key of the row it reveals; none for a page.
    pub row: Option<String>,
    /// A page of its own ("Pages").
    pub top: bool,
}

/// The rail's search: its field, the lit result, and the row being revealed.
#[derive(Default)]
pub struct Find {
    pub query: TextEdit,
    /// The result the arrows light, by id; the first when none is.
    pub highlighted: Option<String>,
    reveal: Option<Reveal>,
}

/// A row a result opened: lit until `at + LIT_S`, then fading until `at + LIT_S + FADE_S`.
struct Reveal {
    row: String,
    at: f64,
    /// Whether its fade has started (drawn by a poll at or after `at + LIT_S`).
    fading: bool,
}

impl Find {
    /// The row being revealed, lit or fading.
    pub fn reveal_row(&self) -> Option<&str> {
        self.reveal.as_ref().map(|r| r.row.as_str())
    }
}

/// Whether the rail shows results instead of its pages.
pub fn active(s: &App) -> bool {
    !state(s).find.query.text.trim().is_empty()
}

/// Whether `row` is being revealed: `Some(true)` while lit, `Some(false)` while it fades.
pub fn reveal_of(s: &App, row: &str) -> Option<bool> {
    let r = state(s).find.reveal.as_ref().filter(|r| r.row == row)?;
    Some(!r.fading)
}

/// Clears the query and the highlight, keeping the field's focus.
pub fn clear(s: &mut App) {
    let find = &mut state_mut(s).find;
    let focused = find.query.focused;
    find.query = TextEdit::default();
    find.query.focused = focused;
    find.highlighted = None;
}

/// Ends a reveal: another page was opened.
pub fn leave(s: &mut App) {
    state_mut(s).find.reveal = None;
}

/// React-stage system: starts the lit row's fade and drops it once faded.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let Some(r) = &state(s).find.reveal else { return false };
    let (fade_at, end_at) = (r.at + LIT_S, r.at + LIT_S + FADE_S);
    if !super::is_open(s) || now >= end_at {
        state_mut(s).find.reveal = None;
        return true;
    }
    if now < fade_at {
        crate::tick::wake_in(tx, now, fade_at);
        return false;
    }
    crate::tick::wake_in(tx, now, end_at);
    if r.fading {
        return false;
    }
    // This frame draws the mark faded, which its motion animates.
    if let Some(r) = &mut state_mut(s).find.reveal {
        r.fading = true;
    }
    true
}

thread_local! {
    /// The row the page being drawn reveals, and whether it's still lit.
    static REVEALING: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
}

/// Sets what [`reveal_mark`] lights while the screen draws its page.
pub(super) fn drawing(s: &App) {
    let now = state(s).find.reveal.as_ref().map(|r| (r.row.clone(), !r.fading));
    REVEALING.with_borrow_mut(|d| *d = now);
}

/// The highlight behind row `key` while a result reveals it: a first child, pinned under the
/// row and `inset` past its sides.
pub fn reveal_mark(p: &Pal, key: &str, inset: f32) -> Option<El> {
    reveal_mark_around(p, key, inset, 0.0)
}

/// [`reveal_mark`], also `above` past the top and bottom: for a block whose own edges are drawn
/// (a plugin's section, its title and card).
pub fn reveal_mark_around(p: &Pal, key: &str, inset: f32, above: f32) -> Option<El> {
    let lit = REVEALING.with_borrow(|d| d.as_ref().filter(|(row, _)| row == key).map(|(_, lit)| *lit))?;
    let fade = rune::Curve::tween(FADE_S as f32, rune::Easing::cubic(0.0, 0.0, 0.58, 1.0));
    Some(
        el().key("search-reveal")
            .pin(Some(-inset), Some(-above), Some(-inset), Some(-above))
            .radius(6.0)
            .fill(p.layer3)
            .opacity(if lit { 1.0 } else { 0.0 })
            .opacity_motion(if lit { rune::Anim::INSTANT } else { fade.into() }),
    )
}

/// Every entry: the pages, the shell's and the app's rows, the shortcuts, the plugins, their pages and sections.
pub fn index(s: &App) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut pages: Vec<Page> = super::pages(s);
    pages.extend(s.plugins.pages().into_iter().map(|(id, _)| Page::Plugin(id)));
    for page in pages {
        let label = super::view::page_label(s, page);
        let keywords = match page {
            Page::Appearance => "look colors theme fonts",
            Page::Notifications => "toasts alerts messages history",
            Page::Shortcuts => "keybind keyboard hotkey keys",
            Page::Plugins => "extensions addons scripts",
            Page::About => "version license credits",
            _ => "",
        };
        let where_ = if matches!(page, Page::Plugin(_)) { t!("settings.from_plugins").to_owned() } else { label.clone() };
        out.push(Entry { id: format!("page:{}", page.id()), title: label, description: String::new(), keywords, where_, page, row: None, top: true });
    }
    for &(page, row, title, description, keywords) in ROWS {
        // General leaves it out where there is no sidebar.
        if row == "sidebar-on-launch" && !crate::shell::has_sidebar(s) {
            continue;
        }
        // And where there is no tray, or the system has no login items.
        if row == "launch-at-login" && !crate::login::shown(s) {
            continue;
        }
        out.push(Entry {
            id: format!("{}:{row}", page.id()),
            title: sleipnir_i18n::I18N.text(title).to_owned(),
            description: sleipnir_i18n::I18N.format(description, &[("name", &s.def.name())]),
            keywords,
            where_: super::view::page_label(s, page),
            page,
            row: Some(format!("setting-{row}")),
            top: false,
        });
    }
    // The app's own pages' rows.
    for page in s.def.settings_pages {
        for row in page.rows {
            out.push(Entry {
                id: format!("{}:{}", page.id, row.key),
                title: (row.title)().to_owned(),
                description: (row.description)().to_owned(),
                keywords: row.keywords,
                where_: (page.title)().to_owned(),
                page: Page::App(page.id),
                row: Some(format!("setting-{}", row.key)),
                top: false,
            });
        }
    }
    let shortcuts = super::view::page_label(s, Page::Shortcuts);
    // Every command the Shortcuts page lists, hidden ones too.
    for c in crate::commands::all(s) {
        out.push(Entry {
            id: format!("shortcut:{}", c.id),
            title: c.title,
            description: String::new(),
            keywords: "shortcut keybind",
            where_: shortcuts.clone(),
            page: Page::Shortcuts,
            row: Some(format!("shortcut-{}", c.id)),
            top: false,
        });
    }
    let plugins = super::view::page_label(s, Page::Plugins);
    for p in s.plugins.iter() {
        let m = &p.plugin.manifest;
        out.push(Entry {
            id: format!("plugin:{}", m.id),
            title: m.name.clone(),
            description: String::new(),
            keywords: "plugin",
            where_: plugins.clone(),
            page: Page::Plugins,
            row: Some(format!("setting-plugin-{}", m.id)),
            top: false,
        });
    }
    // The sections plugins add to the app's pages, found as rows of those pages.
    for (id, host, title, description) in s.plugins.all_sections() {
        let Some(page) = Page::ALL.into_iter().find(|p| p.id() == host) else { continue };
        out.push(Entry {
            id: format!("section:{id}"),
            title,
            description,
            keywords: "plugin",
            where_: super::view::page_label(s, page),
            page,
            row: Some(format!("plugin-section-{id}")),
            top: false,
        });
    }
    out
}

/// The app's rows: page, row key (after `setting-`), title, description, more words to match.
const ROWS: &[(Page, &str, I18nKey, I18nKey, &str)] = &[
    (Page::General, "language", key!("settings.language"), key!("settings.language.desc"), "locale translation"),
    (Page::General, "sidebar-on-launch", key!("settings.sidebar_on_launch"), key!("settings.sidebar_on_launch.desc"), "start window"),
    (
        Page::General,
        "launch-at-login",
        key!("settings.launch_at_login"),
        key!("settings.launch_at_login.desc"),
        "startup login boot autostart open at login",
    ),
    (Page::Appearance, "scheme", key!("settings.scheme"), key!("settings.scheme.desc"), "dark mode light mode system"),
    (Page::Appearance, "theme", key!("settings.theme"), key!("settings.theme.desc"), "colors palette"),
    (Page::Appearance, "zoom", key!("settings.zoom"), key!("settings.zoom.desc"), "scale size text larger bigger smaller accessibility"),
    (Page::Appearance, "reduce-motion", key!("settings.reduce_motion"), key!("settings.reduce_motion.desc"), "animation accessibility"),
    (Page::Appearance, "system-titlebar", key!("settings.system_titlebar"), key!("settings.system_titlebar.desc"), "window frame native decorations"),
    (Page::Appearance, "ui-font", key!("settings.ui_font"), key!("settings.ui_font.desc"), "interface typeface"),
    (Page::Appearance, "code-font", key!("settings.code_font"), key!("settings.code_font.desc"), "monospace typeface"),
    (Page::Notifications, "toast-spot", key!("settings.toast_spot"), key!("settings.toast_spot.desc"), "toast position corner where"),
    (Page::Notifications, "toast-secs", key!("settings.toast_secs"), key!("settings.toast_secs.desc"), "toast duration timeout seconds dismiss"),
    (Page::Shortcuts, "leader-key", key!("settings.shortcuts.leader"), key!("settings.shortcuts.leader.desc"), "prefix tmux vim keys in turn"),
    (Page::Shortcuts, "key-hints", key!("settings.key_hints"), key!("settings.key_hints.desc"), "which-key leader popup position corner"),
];

/// Entries naming any of the query's words, pages first, then the best match (the whole
/// title, every word in the title, in title and keywords, anywhere), then by title.
pub fn rank(query: &str, items: Vec<Entry>) -> Vec<Entry> {
    let value = normalize(query);
    if value.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&str> = value.split(' ').collect();
    let mut scored: Vec<(Entry, u8)> = items
        .into_iter()
        .filter_map(|item| {
            let title = normalize(&item.title);
            let primary = normalize(&format!("{} {}", item.title, item.keywords));
            let all_text = format!("{primary} {}", normalize(&item.description));
            if !tokens.iter().any(|t| all_text.contains(t)) {
                return None;
            }
            let all = |hay: &str| tokens.iter().all(|t| hay.contains(t));
            let score = if title == value {
                4
            } else if all(&title) {
                3
            } else if all(&primary) {
                2
            } else {
                1
            };
            Some((item, score))
        })
        .collect();
    scored.sort_by(|(a, sa), (b, sb)| b.top.cmp(&a.top).then(sb.cmp(sa)).then_with(|| a.title.cmp(&b.title)));
    scored.into_iter().map(|(e, _)| e).collect()
}

fn normalize(value: &str) -> String {
    value.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The results as shown: the first `SHOWN`, pages before settings; and whether there are more.
pub fn shown(s: &App) -> (Vec<Entry>, bool) {
    let all = rank(&state(s).find.query.text, index(s));
    let more = all.len() > SHOWN;
    (all.into_iter().take(SHOWN).collect(), more)
}

fn highlighted_index(list: &[Entry], highlighted: Option<&str>) -> usize {
    highlighted.and_then(|id| list.iter().position(|e| e.id == id)).unwrap_or(0)
}

/// Opens result `e`: its page, its row scrolled to the middle and lit, and its control focused
/// (with its ring), so Space or the arrows change it at once; Escape hands the keys back to the
/// results ([`back_to_results`]). A page, or a row without a control, leaves focus where it is.
pub fn open(s: &mut App, e: &Entry, tx: &mut Tx) {
    tx.instant();
    state_mut(s).find.highlighted = Some(e.id.clone());
    if state(s).page != e.page {
        super::show_page(s, e.page);
    }
    match &e.row {
        Some(row) => {
            let at = s.clock;
            state_mut(s).find.reveal = Some(Reveal { row: row.clone(), at, fading: false });
            tx.scroll_center(row.clone());
            // The row's first focusable child takes it: its switch, select, field or keys.
            tx.focus(row.clone(), true);
            tx.wake_after(std::time::Duration::from_secs_f64(LIT_S));
        }
        None => {
            leave(s);
            tx.scroll_to_instant("settings-scroll", 0.0, 0.0);
        }
    }
}

/// Opens the highlighted result (Enter in the field).
pub fn submit(s: &mut App, tx: &mut Tx) {
    let (list, _) = shown(s);
    let at = highlighted_index(&list, state(s).find.highlighted.as_deref());
    if let Some(e) = list.get(at) {
        open(s, e, tx);
    }
}

/// Escape outside the field while a search holds a query: the field takes the keys again, the
/// results kept, so a second Escape clears them and only a third leaves Settings.
pub fn back_to_results(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key != Key::Escape || !active(s) || state(s).find.query.focused {
        return false;
    }
    focus(s, tx);
    true
}

/// `settings.search`: focuses the field, its text selected.
pub fn focus(s: &mut App, tx: &mut Tx) {
    tx.instant();
    let q = &mut state_mut(s).find.query;
    q.focused = true;
    let end = q.text.len();
    q.set_selection(0, end);
}

/// The field's keys, before its editor: Escape clears a query; with one, ↑↓ Home End move the
/// highlight.
pub fn field_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if state(s).find.query.is_composing() || !active(s) {
        return false;
    }
    if ev.key == Key::Escape {
        tx.instant();
        clear(s);
        return true;
    }
    if ev.mods.shift || ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo {
        return false;
    }
    let (list, _) = shown(s);
    if list.is_empty() {
        return false;
    }
    let at = highlighted_index(&list, state(s).find.highlighted.as_deref());
    let next = match ev.key {
        Key::Down => (at + 1) % list.len(),
        Key::Up => at.checked_sub(1).unwrap_or(list.len() - 1),
        Key::Home => 0,
        Key::End => list.len() - 1,
        _ => return false,
    };
    tx.instant();
    state_mut(s).find.highlighted = Some(list[next].id.clone());
    tx.scroll_into_view(format!("settings-result-{next}"));
    true
}
