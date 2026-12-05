//! Pickers: dates, times and colours. They show a fixed day, so the page draws the same any day.

use orcflow_shell::App;
use orcflow_ui::forms::{ColorPicker, DateField, DateFieldState, DatePicker, DatePickerState, DateValue, Hsv, TimeField, TimeFieldState, TimeValue};
use orcflow_ui::foundations::Theme;
use orcflow_ui::palette::Pal;
use rune::{Cx, El};

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The day the pickers call today.
const TODAY: (i32, u8, u8) = (2026, 12, 5);
/// The colour the picker starts on: the accent's hue.
const HUE: (f32, f32, f32) = (212.0, 0.7, 0.9);

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let k = t.k;
    let today = DateValue::new(TODAY.0, TODAY.1, TODAY.2);
    let mut dates = Vec::new();
    if let Some(day) = today {
        let field = DateFieldState::new(Some(day));
        let calendar = DatePickerState::new(Some(day));
        dates.push(specimen(t, "date-field", "Field", vec![DateField::new(&field).today(day).label("Due").build(k, layer).key("date-field-due")]));
        dates.push(specimen(
            t,
            "date-calendar",
            "Calendar",
            vec![DatePicker::new(&calendar).today(day).label("Due").build(k).key("date-calendar-due")],
        ));
    }
    let time = TimeFieldState::new(TimeValue::new(9, 30, 0));
    dates.push(specimen(t, "time-field", "Time", vec![TimeField::new(&time).label("Starts at").build(k).key("time-field-starts")]));
    let colour = specimens(
        "colour-rows",
        vec![specimen(t, "colour", "Picker", vec![ColorPicker::new(Hsv::new(HUE.0, HUE.1, HUE.2)).label("Accent").build(k).key("colour-accent")])],
    );
    page(
        t,
        "pickers",
        "Pickers",
        "Dates, times and colours. A shortcut recorder and a combobox keep their state in the app's, so they join this page once the gallery has state of its own.",
        vec![section(t, "section-dates", "Dates and times", specimens("date-rows", dates)), section(t, "section-colour", "Colour", colour)],
    )
}
