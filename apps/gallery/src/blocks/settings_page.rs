//! Settings page.
//!
//! An app's settings window in a framed preview, live: [`SettingsPage`] with four pages
//! (General, Appearance, Notifications, About) of the library's own rows, and a working search
//! over the rows it shows. The state is in a kernel slot ([`SETTINGS_PAGE`]) the
//! [`SettingsPageDemo`] feature registers: the open page, the query, the lit result and which
//! toggles are on.
//!
//! - **Pages**: the rail's tabs open them; a page is [`FormSection`]s of [`ToggleRow`]s (they flip
//!   their state) and [`SettingRow`]s (their buttons do nothing).
//! - **Search**: type to list the matching pages and settings (built from the same table as the
//!   rows, so they cannot drift apart); Up and Down light a result, Enter opens it (its page
//!   and its row scrolled into view) and Escape clears the field.
//!
//! The preview is a fixed [`PREVIEW_W`] × [`PREVIEW_H`] box. Keys: `settings-preview`, the block
//! `prefs` (its parts `prefs-rail`, `prefs-page-<id>`, `prefs-result-<id>`, `prefs-body`…), the
//! rows `row-<id>` (their controls `row-<id>-control`) and the sections `section-<page>-<n>`.

use rune::{Cx, El, Icon, TextEdit, Tx, col, row};
use sleipnir_blocks::settings::{PageItem, SettingsEntry, SettingsPage};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::forms::section::FormSection;
use sleipnir_ui::forms::setting_row::{SettingRow, ToggleRow};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::icons;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The preview's size.
const PREVIEW_W: f32 = 720.0;
const PREVIEW_H: f32 = 460.0;

/// The pages, in the rail's order: id, title, icon.
const PAGES: [(&str, &str, &Icon); 4] = [
    ("general", "General", &icons::CUBE),
    ("appearance", "Appearance", &icons::APPEARANCE),
    ("notifications", "Notifications", &icons::NOTIFICATIONS),
    ("about", "About", &icons::INFO),
];

/// What a row is: a toggle (and whether it starts on) or a choice the gallery only shows.
#[derive(Clone, Copy)]
enum Control {
    Toggle(bool),
    Choice(&'static str),
}

/// One row of a page: the table the page and the search are both built from.
struct Row {
    id: &'static str,
    page: &'static str,
    section: &'static str,
    title: &'static str,
    note: Option<&'static str>,
    control: Control,
    keywords: &'static [&'static str],
}

const fn row_of(
    id: &'static str,
    page: &'static str,
    section: &'static str,
    title: &'static str,
    note: Option<&'static str>,
    control: Control,
    keywords: &'static [&'static str],
) -> Row {
    Row { id, page, section, title, note, control, keywords }
}

const ROWS: [Row; 12] = [
    row_of("launch", "general", "Startup", "Launch at login", None, Control::Toggle(true), &["startup", "boot", "open"]),
    row_of("menubar", "general", "Startup", "Show in the menu bar", Some("Keeps the app one click away."), Control::Toggle(false), &["tray"]),
    row_of("language", "general", "Region", "Language", None, Control::Choice("English"), &["locale", "translate"]),
    row_of(
        "theme",
        "appearance",
        "Look",
        "Theme",
        Some("Follows the system unless you pick one."),
        Control::Choice("System"),
        &["dark", "light", "mode"],
    ),
    row_of("accent", "appearance", "Look", "Accent colour", None, Control::Choice("Blue"), &["colour", "color", "tint"]),
    row_of(
        "motion",
        "appearance",
        "Motion",
        "Reduce motion",
        Some("Cuts out the animations."),
        Control::Toggle(false),
        &["animation", "accessibility"],
    ),
    row_of("sidebar", "appearance", "Motion", "Translucent sidebar", None, Control::Toggle(true), &["blur", "vibrancy"]),
    row_of("sounds", "notifications", "Alerts", "Play sounds", None, Control::Toggle(true), &["audio", "chime"]),
    row_of("badges", "notifications", "Alerts", "Show badges", Some("A count on the app's icon."), Control::Toggle(true), &["dock", "count"]),
    row_of("quiet", "notifications", "Alerts", "Do not disturb", None, Control::Choice("Off"), &["mute", "silence"]),
    row_of("version", "about", "This app", "Version", None, Control::Choice("1.0.0"), &["build", "release"]),
    row_of("updates", "about", "This app", "Check for updates", Some("Looks once a day."), Control::Toggle(true), &["upgrade", "release"]),
];

/// The page's state: the open page, the query, the lit result, and the toggles that are on.
pub struct SettingsPageState {
    pub page: &'static str,
    pub query: TextEdit,
    pub lit: Option<String>,
    on: Vec<bool>,
}

impl Default for SettingsPageState {
    fn default() -> Self {
        let on = ROWS.iter().map(|r| matches!(r.control, Control::Toggle(true))).collect();
        Self { page: PAGES[0].0, query: TextEdit::new(""), lit: None, on }
    }
}

pub static SETTINGS_PAGE: Slot<SettingsPageState> = Slot::new();

/// The page's feature: its state's slot.
pub struct SettingsPageDemo;

impl Feature<App> for SettingsPageDemo {
    fn id(&self) -> &'static str {
        "gallery.settings-page"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&SETTINGS_PAGE);
    }
}

fn state_mut(s: &mut App) -> &mut SettingsPageState {
    s.kernel.slots.get_mut(&SETTINGS_PAGE)
}

/// The title of page `id`.
fn page_title(id: &str) -> &'static str {
    PAGES.iter().find(|p| p.0 == id).map_or("", |p| p.1)
}

/// What the search can find: the pages, then every row, found under its page's title.
fn entries() -> Vec<SettingsEntry> {
    let pages = PAGES.iter().map(|p| SettingsEntry::page(p.0, p.1));
    let rows = ROWS.iter().map(|r| SettingsEntry::setting(r.id, r.title, page_title(r.page)).keywords(r.keywords.iter().copied()));
    pages.chain(rows).collect()
}

/// A result opened: its page, and for a row, the row lit and scrolled into view.
fn open(s: &mut App, id: &str, tx: &mut Tx) {
    tx.instant();
    let st = state_mut(s);
    if let Some(p) = PAGES.iter().find(|p| p.0 == id) {
        st.page = p.0;
    } else if let Some(r) = ROWS.iter().find(|r| r.id == id) {
        st.page = PAGES.iter().find(|p| p.0 == r.page).map_or(st.page, |p| p.0);
        tx.scroll_into_view(format!("row-{id}"));
    }
    st.lit = Some(id.to_owned());
}

/// A choice the gallery ignores: the preview shows what a row looks like, not what it does.
fn choice(t: Theme, id: &str, value: &str) -> El {
    Button::new(value).variant(ButtonVariant::Neutral).on_press(|_: &mut App, _: &mut Tx| {}).build(t.k).key(format!("row-{id}-control"))
}

fn row_el(t: Theme, i: usize, on: bool) -> El {
    let r = &ROWS[i];
    let key = format!("row-{}", r.id);
    match r.control {
        Control::Toggle(_) => {
            let mut toggle = ToggleRow::new(r.title, on);
            if let Some(note) = r.note {
                toggle = toggle.description(note);
            }
            toggle.on_toggle(move |s: &mut App, next: bool, _: &mut Tx| state_mut(s).on[i] = next).build(t).key(key)
        }
        Control::Choice(value) => {
            let mut setting = SettingRow::new(r.title);
            if let Some(note) = r.note {
                setting = setting.description(note);
            }
            setting.control(choice(t, r.id, value)).build(t).key(key)
        }
    }
}

/// Page `id`'s rows as sections, in the order the table lists them.
fn sections(t: Theme, state: &SettingsPageState) -> Vec<El> {
    let mut labels: Vec<&str> = Vec::new();
    for r in ROWS.iter().filter(|r| r.page == state.page) {
        if !labels.contains(&r.section) {
            labels.push(r.section);
        }
    }
    labels
        .into_iter()
        .enumerate()
        .map(|(n, label)| {
            let rows = ROWS.iter().enumerate().filter(|(_, r)| r.page == state.page && r.section == label).map(|(i, _)| row_el(t, i, state.on[i]));
            FormSection::new(label).rows(rows).build(t).key(format!("section-{}-{n}", state.page))
        })
        .collect()
}

/// The settings window at the state, in a fixed box.
fn preview(t: Theme, state: &SettingsPageState) -> El {
    let version =
        row().key("version-row").w_full().h(SPACE.xl).px(SPACE.sm).center_y().child(t.typeset(TextRole::Description, "Gallery 1.0").color(t.muted()));
    let block = SettingsPage::new("prefs", "Settings")
        .pages(PAGES.iter().map(|p| PageItem::new(p.0, p.1).icon(p.2)))
        .current(state.page)
        .sections(sections(t, state))
        .foot(version)
        .entries(entries())
        .query(&state.query)
        .highlight(state.lit.as_deref())
        .on_page(|s: &mut App, id: &str, _: &mut Tx| {
            if let Some(p) = PAGES.iter().find(|p| p.0 == id) {
                state_mut(s).page = p.0;
            }
        })
        .on_edit(|s: &mut App| &mut state_mut(s).query)
        .on_query(|s: &mut App, _: &mut Tx| state_mut(s).lit = None)
        .on_move(|s: &mut App, id: &str, _: &mut Tx| state_mut(s).lit = Some(id.to_owned()))
        .on_open(|s: &mut App, id: &str, tx: &mut Tx| open(s, id, tx))
        .on_clear(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            let st = state_mut(s);
            st.query.clear();
            st.lit = None;
        })
        .build(t);
    col().key("settings-preview").w(PREVIEW_W).h(PREVIEW_H).radius(RADIUS.lg).clip_rounded(RADIUS.lg).border(t.hair, t.border_muted()).child(block)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let state = s.kernel.slots.get(&SETTINGS_PAGE);
    page(
        t,
        "settings-page",
        "Settings page",
        "An app's settings: the rail of pages and its search beside the current page.",
        vec![section(
            t,
            "section-prefs",
            "Live: pick a page, flip a toggle, type to search (↑↓ light a result, Enter opens it, Esc clears)",
            preview(t, state),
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

    /// Enough frames for the page's rows to lay out and the leaving page to go.
    const SETTLE: usize = 12;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "settings-page"));
        settle(&mut rt);
        rt
    }

    fn state(rt: &Runtime<App>) -> &SettingsPageState {
        rt.state.kernel.slots.get(&SETTINGS_PAGE)
    }

    fn info(rt: &Runtime<App>, key: &str) -> rune::ElementInfo {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).unwrap_or_else(|| panic!("no {key}"))
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        info(rt, key).rect
    }

    fn press_key(rt: &mut Runtime<App>, key: Key) {
        press(rt, key, Mods::default());
        settle(rt);
    }

    fn go(rt: &mut Runtime<App>, key: &str) {
        click(rt, key);
        settle(rt);
    }

    /// Focuses the field and types `text`.
    fn search(rt: &mut Runtime<App>, text: &str) {
        go(rt, "prefs-search");
        type_text(rt, text);
        settle(rt);
    }

    #[test]
    fn gallery_settings_page_draws_the_block_in_the_framed_preview() {
        let rt = opened();
        for key in ["settings-preview", "prefs", "prefs-rail", "prefs-search", "prefs-pages", "prefs-body", "prefs-foot", "version-row"] {
            assert!(shown(&rt, key), "{key}");
        }
        for (id, _, _) in PAGES {
            assert!(shown(&rt, &format!("prefs-page-{id}")), "{id}");
        }
        let b = rect(&rt, "settings-preview");
        assert_eq!((b[2], b[3]), (PREVIEW_W, PREVIEW_H));
        let f = rect(&rt, "prefs");
        assert!(f[2] <= PREVIEW_W && f[3] <= PREVIEW_H && f[2] > PREVIEW_W - 4.0 && f[3] > PREVIEW_H - 4.0, "{f:?}");
    }

    #[test]
    fn gallery_settings_page_every_page_and_the_search_results_fit_the_box() {
        let mut rt = opened();
        let b = rect(&rt, "settings-preview");
        let within = |r: [f32; 4]| r[0] >= b[0] - 0.5 && r[1] >= b[1] - 0.5 && r[0] + r[2] <= b[0] + b[2] + 0.5 && r[1] + r[3] <= b[1] + b[3] + 0.5;
        for (id, _, _) in PAGES {
            go(&mut rt, &format!("prefs-page-{id}"));
            assert_eq!(state(&rt).page, id);
            for r in ROWS.iter().filter(|r| r.page == id) {
                assert!(
                    within(rect(&rt, &format!("row-{}", r.id))),
                    "{} of {id} in the box: {:?} in {b:?}",
                    r.id,
                    rect(&rt, &format!("row-{}", r.id))
                );
            }
            assert!(within(rect(&rt, "prefs-foot")) && within(rect(&rt, "prefs-pages")), "{id}");
        }
        search(&mut rt, "e");
        assert!(rt.elements().iter().any(|e| e.role == "option"), "the results show");
        let view = rect(&rt, "prefs-results-scroll");
        assert!(within(view), "the results' scroll is in the box: {view:?}");
    }

    #[test]
    fn gallery_settings_page_a_page_press_opens_that_page_and_its_rows() {
        let mut rt = opened();
        assert!(shown(&rt, "row-launch") && !shown(&rt, "row-theme"));
        go(&mut rt, "prefs-page-appearance");
        assert_eq!(state(&rt).page, "appearance");
        assert!(shown(&rt, "row-theme") && shown(&rt, "row-motion") && !shown(&rt, "row-launch"));
        let detail = info(&rt, "prefs-detail");
        assert_eq!((detail.role, detail.label.as_deref()), ("region", Some("Appearance")), "the page is a region named by its title");
    }

    #[test]
    fn gallery_settings_page_a_toggle_row_flips_its_state() {
        let mut rt = opened();
        let at = |rt: &Runtime<App>| state(rt).on[0];
        assert!(at(&rt), "Launch at login starts on");
        go(&mut rt, "row-launch");
        assert!(!at(&rt));
        go(&mut rt, "row-launch");
        assert!(at(&rt));
    }

    #[test]
    fn gallery_settings_page_typing_lists_matches_by_group_and_enter_opens_one() {
        let mut rt = opened();
        search(&mut rt, "dark");
        assert!(!shown(&rt, "prefs-pages"), "the pages give way to the results");
        assert!(shown(&rt, "prefs-results") && shown(&rt, "prefs-result-theme"), "Theme is found by its keyword");
        assert!(shown(&rt, "prefs-group-settings") && !shown(&rt, "prefs-group-pages"));
        press_key(&mut rt, Key::Enter);
        assert_eq!(state(&rt).page, "appearance", "Enter opened the lit (first) result's page");
        assert_eq!(state(&rt).lit.as_deref(), Some("theme"));
        assert!(shown(&rt, "row-theme"));
        press_key(&mut rt, Key::Escape);
        assert!(state(&rt).query.text.is_empty() && state(&rt).lit.is_none());
        assert!(shown(&rt, "prefs-pages") && !shown(&rt, "prefs-results"));
    }

    #[test]
    fn gallery_settings_page_up_and_down_light_a_result_and_a_press_opens_it() {
        let mut rt = opened();
        search(&mut rt, "o");
        press_key(&mut rt, Key::Down);
        let first = state(&rt).lit.clone();
        assert!(first.is_some(), "Down lit a result");
        press_key(&mut rt, Key::Up);
        assert_ne!(state(&rt).lit, first, "Up lit the one before");
        go(&mut rt, "prefs-result-sounds");
        assert_eq!((state(&rt).page, state(&rt).lit.as_deref()), ("notifications", Some("sounds")));
        assert!(shown(&rt, "row-sounds"));
    }

    #[test]
    fn gallery_settings_page_pages_are_found_as_pages_and_nothing_says_so() {
        let mut rt = opened();
        search(&mut rt, "about");
        assert!(shown(&rt, "prefs-group-pages") && shown(&rt, "prefs-result-about"));
        press_key(&mut rt, Key::Enter);
        assert_eq!(state(&rt).page, "about");
        press_key(&mut rt, Key::Escape);
        search(&mut rt, "zzzz");
        assert!(shown(&rt, "prefs-empty") && !shown(&rt, "prefs-results"));
    }

    #[test]
    fn gallery_settings_page_the_entries_are_the_pages_and_every_row_once() {
        let all = entries();
        assert_eq!(all.len(), PAGES.len() + ROWS.len());
        let mut ids: Vec<_> = all.iter().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "ids are unique");
        for r in &ROWS {
            assert!(PAGES.iter().any(|p| p.0 == r.page), "{} is on a page of the rail", r.id);
        }
    }
}
