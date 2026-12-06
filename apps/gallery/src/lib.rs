//! Gallery: the UI library's storybook. Each sidebar view is one page of `orcflow-ui`
//! (foundations first, then a page per component category as they land), and each page is a
//! `--snap` scene, so its golden images in light and dark show every change to what it draws.
//!
//! `cargo run -p orcflow-gallery` opens it; `--snap out.png --scene NAME` draws one page.
//!
//! A page shows the library's pieces as an app would use them: built from a
//! [`Theme`](orcflow_ui::foundations::Theme), with no colour or size of its own.

#![forbid(unsafe_code)]

mod data;
mod elements;
mod feedback;
mod forms;
mod foundations;
mod layout;
mod navigation;
mod overlay;
mod page;

use orcflow_shell::{AppDef, Config, Scene, View, views};

/// Gallery.
pub static DEF: AppDef = AppDef {
    config: Config::new(include_str!("../orcflow.json")),
    version: env!("CARGO_PKG_VERSION"),
    scenes: SCENES,
    bundled: Vec::new,
    features: &[&data::tables::Tables],
    views: VIEWS,
    settings_pages: &[],
    set_locale: None,
    tray_icon: None,
    tray_state: None,
    tray_text: None,
};

/// One view per page, in the order the sidebar lists them; the first is open at launch.
pub const VIEWS: &[View] = &[
    View { id: "colors", title: || "Colours", render: foundations::colors },
    View { id: "type", title: || "Typography", render: foundations::typography },
    View { id: "space", title: || "Spacing & radius", render: foundations::space },
    View { id: "elevation", title: || "Elevation", render: foundations::elevation },
    View { id: "motion", title: || "Motion", render: foundations::motion },
    View { id: "buttons", title: || "Buttons & links", render: elements::buttons::page_view },
    View { id: "status", title: || "Tags & status", render: elements::status::page_view },
    View { id: "keys", title: || "Keys", render: elements::keys::page_view },
    View { id: "identity", title: || "Avatars & chips", render: elements::identity::page_view },
    View { id: "inputs", title: || "Inputs", render: forms::inputs::page_view },
    View { id: "choices", title: || "Choices", render: forms::choices::page_view },
    View { id: "pickers", title: || "Pickers", render: forms::pickers::page_view },
    View { id: "values", title: || "Search & values", render: forms::values::page_view },
    View { id: "settings", title: || "Settings rows", render: forms::settings::page_view },
    View { id: "cards", title: || "Cards & drops", render: forms::cards::page_view },
    View { id: "notices", title: || "Alerts & empty states", render: feedback::notices::page_view },
    View { id: "progress", title: || "Progress & loading", render: feedback::progress::page_view },
    View { id: "toasts", title: || "Toasts & states", render: feedback::toasts::page_view },
    View { id: "dialogs", title: || "Dialogs & confirms", render: overlay::dialogs::page_view },
    View { id: "menus", title: || "Menus & popovers", render: overlay::menus::page_view },
    View { id: "command-palette", title: || "Command palette", render: overlay::palette::page_view },
    View { id: "pages", title: || "Pages & sections", render: layout::pages::page_view },
    View { id: "panes", title: || "Panes & docks", render: layout::panes::page_view },
    View { id: "details", title: || "Lists & details", render: layout::details::page_view },
    View { id: "tabs", title: || "Tabs & crumbs", render: navigation::tabs::page_view },
    View { id: "sidebar-nav", title: || "Sidebar nav", render: navigation::sidebar::page_view },
    View { id: "search-keys", title: || "Search & keys", render: navigation::search::page_view },
    View { id: "steps", title: || "Steps & pages", render: navigation::steps::page_view },
    View { id: "lists", title: || "Lists", render: data::lists::page_view },
    View { id: "records", title: || "Records", render: data::records::page_view },
    View { id: "tables", title: || "Tables & trees", render: data::tables::page_view },
];

/// A scene per page but the first, which the start draws.
pub const SCENES: &[Scene] = &[
    ("type", |s| views::open(s, "type")),
    ("space", |s| views::open(s, "space")),
    ("elevation", |s| views::open(s, "elevation")),
    ("motion", |s| views::open(s, "motion")),
    ("buttons", |s| views::open(s, "buttons")),
    ("status", |s| views::open(s, "status")),
    ("keys", |s| views::open(s, "keys")),
    ("identity", |s| views::open(s, "identity")),
    ("inputs", |s| views::open(s, "inputs")),
    ("choices", |s| views::open(s, "choices")),
    ("pickers", |s| views::open(s, "pickers")),
    ("values", |s| views::open(s, "values")),
    ("settings", |s| views::open(s, "settings")),
    ("cards", |s| views::open(s, "cards")),
    ("notices", |s| views::open(s, "notices")),
    ("progress", |s| views::open(s, "progress")),
    ("toasts", |s| views::open(s, "toasts")),
    ("dialogs", |s| views::open(s, "dialogs")),
    ("menus", |s| views::open(s, "menus")),
    ("command-palette", |s| views::open(s, "command-palette")),
    ("pages", |s| views::open(s, "pages")),
    ("panes", |s| views::open(s, "panes")),
    ("details", |s| views::open(s, "details")),
    ("tabs", |s| views::open(s, "tabs")),
    ("sidebar-nav", |s| views::open(s, "sidebar-nav")),
    ("search-keys", |s| views::open(s, "search-keys")),
    ("steps", |s| views::open(s, "steps")),
    ("lists", |s| views::open(s, "lists")),
    ("records", |s| views::open(s, "records")),
    ("tables", |s| views::open(s, "tables")),
];
