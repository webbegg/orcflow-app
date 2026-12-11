//! Dashboard.
//!
//! A dashboard app's window in a framed preview, live: the open place is in a kernel slot
//! ([`DASHBOARD`]) the [`Dashboard`] feature registers, so pressing a sidebar row selects it and
//! the titlebar's title and the main page follow.
//!
//! - **Overview**: a [`DashboardPage`] of a stats strip and four panels in two columns: a small
//!   list, a week of [`DailyBars`], an [`ActivityFeed`] and a [`DescriptionList`].
//! - **Reports** and **Team**: the same page with one panel each.
//!
//! The window is a fixed [`PREVIEW_W`] × [`PREVIEW_H`] box with a [`SIDEBAR_W`] sidebar (a brand
//! header, the three places, a foot); the page scrolls inside it. Keys: `dashboard-preview`, the
//! shell `dash` (`dash-brand`, `dash-nav-overview`, `-reports`, `-team`, `dash-foot`,
//! `dash-title`, `dash-actions`) and the pages `dash-home`, `dash-reports` and `dash-team`.

use rune::{Cx, El, Icon, Tx, col};
use sleipnir_blocks::dashboard::{DashboardPage, DashboardShell, Panel};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::data::activity_feed::{ActivityEvent, ActivityFeed};
use sleipnir_ui::data::daily_bars::DailyBars;
use sleipnir_ui::data::description_list::DescriptionList;
use sleipnir_ui::data::list_row::ListRow;
use sleipnir_ui::data::stat_strip::StatStrip;
use sleipnir_ui::data::stat_tiles::Stat;
use sleipnir_ui::elements::icon_tile::{IconTile, TILE_SM};
use sleipnir_ui::elements::{Button, ButtonVariant, Link};
use sleipnir_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use sleipnir_ui::icons;
use sleipnir_ui::layout::app_shell::INSET;
use sleipnir_ui::layout::page::is_narrow;
use sleipnir_ui::navigation::nav_item::NavItem;
use sleipnir_ui::navigation::sidebar_nav::{NavSection, SidebarNav};
use sleipnir_ui::palette::Pal;

use crate::page::{page, section};

/// The preview's size.
const PREVIEW_W: f32 = 720.0;
const PREVIEW_H: f32 = 460.0;
/// The preview's sidebar.
const SIDEBAR_W: f32 = 180.0;
/// Today, as a day number (days since 1970-01-01), for the activity feed.
const TODAY: i64 = 20_000;
/// The week's counts, oldest first, and their labels.
const WEEK: [u32; 7] = [4, 0, 9, 12, 7, 3, 6];
const WEEK_LABELS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// The places the sidebar lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Overview,
    Reports,
    Team,
}

impl Place {
    const ALL: [Place; 3] = [Place::Overview, Place::Reports, Place::Team];

    fn id(self) -> &'static str {
        match self {
            Place::Overview => "overview",
            Place::Reports => "reports",
            Place::Team => "team",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Place::Overview => "Overview",
            Place::Reports => "Reports",
            Place::Team => "Team",
        }
    }

    fn icon(self) -> &'static Icon {
        match self {
            Place::Overview => &icons::CUBE,
            Place::Reports => &icons::FILE_DOCUMENT,
            Place::Team => &icons::BULLET_LIST,
        }
    }
}

/// The page's state: the place the preview shows.
#[derive(Default)]
pub struct DashboardState {
    pub place: Place,
}

pub static DASHBOARD: Slot<DashboardState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Dashboard;

impl Feature<App> for Dashboard {
    fn id(&self) -> &'static str {
        "gallery.dashboard"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&DASHBOARD);
    }
}

/// Shows `place` in the preview.
pub fn go(s: &mut App, place: Place) {
    s.kernel.slots.get_mut(&DASHBOARD).place = place;
}

fn nav(t: Theme, open: Place) -> El {
    let rows = Place::ALL.map(|p| {
        NavItem::new(format!("dash-nav-{}", p.id()), p.title()).icon(p.icon()).selected(p == open).on_select(move |s: &mut App, _: &mut Tx| go(s, p))
    });
    SidebarNav::new("dash-nav-list").section(NavSection::new("dash-places").items(rows)).reveal(true).build(t)
}

fn foot(t: Theme) -> El {
    t.typeset(TextRole::Meta, "Synced just now").key("dash-synced").color(t.muted()).px(SPACE.sm)
}

fn recent(t: Theme) -> El {
    let rows = [("Morning notes", "12 words · Mail", "9:41"), ("Standup", "48 words · Slack", "9:12"), ("Release plan", "130 words · Notes", "Mon")];
    col().w_full().children(
        rows.iter()
            .enumerate()
            .map(|(i, (title, meta, time))| ListRow::new(format!("dash-recent-{i}"), *title).meta(*meta).trailing_text(*time).build(t)),
    )
}

fn week(t: Theme) -> El {
    DailyBars::new("dash-week-bars").days(&WEEK).labels(WEEK_LABELS).build(t)
}

fn activity(t: Theme) -> El {
    ActivityFeed::new("dash-activity", TODAY)
        .event(ActivityEvent::new(TODAY, "Exported the report").meta("report.pdf").time("09:41").icon(&icons::FILE_DOCUMENT))
        .event(ActivityEvent::new(TODAY - 1, "A sync failed").meta("Retried twice").time("18:02").icon(&icons::WARNING).tone(Tone::Warning))
        .build(t)
}

/// Narrow: the value under its key, since the panel's column is not wide.
fn facts(t: Theme, rows: &[(&str, &str)]) -> El {
    rows.iter().fold(DescriptionList::new("dash-facts-list").narrow(true), |list, (k, v)| list.row(*k, *v)).build(t)
}

/// The main region's width, from which a page says whether it is narrow.
const MAIN_W: f32 = PREVIEW_W - SIDEBAR_W - INSET;

fn overview(t: Theme) -> El {
    let stats = StatStrip::new("dash-stats")
        .stat(Stat::new("Dictations", "1,284"))
        .stat(Stat::new("Words", "48,902").delta("+12%").tone(Tone::Success))
        .stat(Stat::new("Streak", "12 days"))
        .build(t);
    DashboardPage::new("dash-home", "Good morning")
        .lead("Here is how Sleipnir did this week.")
        .stats(stats)
        .panel(Panel::new("dash-recent-panel", "Recent").accessory(Link::new("View all").build(t)).child(recent(t)))
        .panel(Panel::new("dash-week-panel", "This week").child(week(t)))
        .panel(Panel::new("dash-activity-panel", "Activity").child(activity(t)))
        .panel(Panel::new("dash-facts-panel", "Details").child(facts(t, &[("Plan", "Pro"), ("Seats", "4"), ("Renews", "Dec 29")])))
        .narrow(is_narrow(MAIN_W))
        .build::<App>(t)
}

fn reports(t: Theme) -> El {
    DashboardPage::new("dash-reports", "Monthly summary")
        .lead("Counts per day over the last week.")
        .panel(Panel::new("dash-month-panel", "Dictations").child(week(t)))
        .narrow(is_narrow(MAIN_W))
        .build::<App>(t)
}

fn team(t: Theme) -> El {
    DashboardPage::new("dash-team", "Who is on the plan")
        .lead("People with a seat.")
        .panel(Panel::new("dash-team-panel", "Seats").child(facts(t, &[("Owner", "Ada"), ("Members", "3"), ("Open seats", "1")])))
        .narrow(is_narrow(MAIN_W))
        .build::<App>(t)
}

/// The dashboard's window at `place`, in a fixed box.
fn preview(t: Theme, place: Place) -> El {
    let page = match place {
        Place::Overview => overview(t),
        Place::Reports => reports(t),
        Place::Team => team(t),
    };
    let mark = IconTile::new(&icons::CUBE).size(TILE_SM).tone(Tone::Accent).build(t);
    let new = Button::new("New report").variant(ButtonVariant::Neutral).build(t.k);
    let shell = DashboardShell::new("dash", "Sleipnir")
        .mark(mark)
        .nav(nav(t, place))
        .foot(foot(t))
        .title(place.title())
        .actions(new)
        .main(page)
        .sidebar_width(SIDEBAR_W)
        .build::<App>(t);
    col().key("dashboard-preview").w(PREVIEW_W).h(PREVIEW_H).radius(RADIUS.lg).clip_rounded(RADIUS.lg).border(t.hair, t.border_muted()).child(shell)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let place = s.kernel.slots.get(&DASHBOARD).place;
    page(
        t,
        "dashboard",
        "Dashboard",
        "A dashboard app's window: its sidebar, titlebar and home page of stats and panels.",
        vec![section(t, "section-dashboard", "The window: press a sidebar row and the title and the page follow", preview(t, place))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    /// Enough frames for the page to lay out and the leaving page to go.
    const SETTLE: usize = 12;
    /// The gallery window's size (`sleipnir.json`): the golden draws only what is inside it.
    const WINDOW_W: f32 = 1100.0;
    const WINDOW_H: f32 = 760.0;

    fn settle(rt: &mut Runtime<App>) {
        for _ in 0..SETTLE {
            rt.frame(1.0 / 60.0);
        }
    }

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "dashboard"));
        settle(&mut rt);
        rt
    }

    fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect).unwrap_or_default()
    }

    fn text(rt: &Runtime<App>, key: &str) -> Option<String> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).and_then(|e| e.text)
    }

    fn place(rt: &Runtime<App>) -> Place {
        rt.state.kernel.slots.get(&DASHBOARD).place
    }

    fn press(rt: &mut Runtime<App>, key: &str) {
        click(rt, key);
        settle(rt);
    }

    #[test]
    fn gallery_dashboard_page_shows_the_window_with_its_stats_and_four_panels() {
        let rt = opened();
        for key in [
            "dashboard-preview",
            "dash",
            "dash-brand",
            "dash-nav-overview",
            "dash-foot",
            "dash-title",
            "dash-actions",
            "dash-home-header",
            "dash-stats",
            "dash-recent-panel",
            "dash-week-panel",
            "dash-activity-panel",
            "dash-facts-panel",
        ] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert_eq!(text(&rt, "dash-title").as_deref(), Some("Overview"));
        assert_eq!(text(&rt, "dash-name").as_deref(), Some("Sleipnir"));
    }

    #[test]
    fn gallery_dashboard_pressing_a_row_selects_it_and_the_titlebar_and_page_follow() {
        let mut rt = opened();
        assert_eq!(place(&rt), Place::Overview);
        let fill = |rt: &Runtime<App>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.fill);
        let before = fill(&rt, "dash-nav-reports");
        press(&mut rt, "dash-nav-reports");
        assert_eq!(place(&rt), Place::Reports);
        assert_eq!(text(&rt, "dash-title").as_deref(), Some("Reports"));
        assert!(shown(&rt, "dash-reports-header") && shown(&rt, "dash-month-panel"));
        assert!(!shown(&rt, "dash-home-header") && !shown(&rt, "dash-stats"), "the overview is gone");
        assert_ne!(fill(&rt, "dash-nav-reports"), before, "the pressed row takes the selected fill");
        press(&mut rt, "dash-nav-team");
        assert_eq!((place(&rt), text(&rt, "dash-title").as_deref()), (Place::Team, Some("Team")));
        assert!(shown(&rt, "dash-team-panel") && !shown(&rt, "dash-month-panel"));
        press(&mut rt, "dash-nav-overview");
        assert!(shown(&rt, "dash-stats") && text(&rt, "dash-title").as_deref() == Some("Overview"));
    }

    #[test]
    fn gallery_dashboard_preview_is_a_fixed_box_the_window_fills() {
        let rt = opened();
        let (b, w) = (rect(&rt, "dashboard-preview"), rect(&rt, "dash"));
        assert_eq!((b[2], b[3]), (PREVIEW_W, PREVIEW_H));
        assert!(w[2] <= PREVIEW_W && w[3] <= PREVIEW_H && w[2] > PREVIEW_W - 4.0 && w[3] > PREVIEW_H - 4.0, "{w:?}");
        for key in ["dash-sidebar", "dash-panel", "dash-recent-panel"] {
            let r = rect(&rt, key);
            assert!(r[0] >= b[0] && r[0] + r[2] <= b[0] + b[2], "{key} {r:?} inside the box {b:?}");
        }
    }

    #[test]
    fn gallery_dashboard_page_fits_one_window_so_its_golden_shows_the_whole_box() {
        let rt = opened();
        let b = rect(&rt, "dashboard-preview");
        assert!(b[0] + b[2] <= WINDOW_W, "the box ends at {} in a window {WINDOW_W} wide", b[0] + b[2]);
        assert!(b[1] + b[3] <= WINDOW_H, "the box ends at {} in a window {WINDOW_H} tall", b[1] + b[3]);
    }

    #[test]
    fn gallery_dashboard_overview_lays_the_panels_in_two_columns() {
        let rt = opened();
        let (a, b) = (rect(&rt, "dash-recent-panel"), rect(&rt, "dash-week-panel"));
        assert_eq!(a[1], b[1], "two panels a row: {a:?} {b:?}");
        assert!(b[0] > a[0] + a[2] && a[2] == b[2], "side by side, equal: {a:?} {b:?}");
        assert!(rect(&rt, "dash-activity-panel")[1] > a[1] + a[3], "the next pair under them");
    }
}
