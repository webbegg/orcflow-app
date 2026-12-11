//! Choices: checkboxes, radios, switches, a slider, segments and a select.

use rune::{Cx, El};
use sleipnir_shell::App;
use sleipnir_ui::forms::{Checkbox, RadioGroup, RadioItem, SegmentedControl, Select, SelectAppearance, Slider, Switch};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// The slider's track, a settings row's control column.
const SLIDER_W: f32 = 240.0;
/// The select's trigger.
const SELECT_W: f32 = 220.0;

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let k = t.k;
    let toggles = specimens(
        "toggle-rows",
        vec![
            specimen(
                t,
                "checkboxes",
                "Checkbox",
                vec![
                    Checkbox::new(true).label("Sync on launch").build(k).key("check-on"),
                    Checkbox::new(false).label("Send usage data").build(k).key("check-off"),
                    Checkbox::new(true).label("Managed").disabled(true).build(k).key("check-disabled"),
                ],
            ),
            specimen(
                t,
                "switches",
                "Switch",
                vec![
                    Switch::new(true).label("Wi-Fi").build(k).key("switch-on"),
                    Switch::new(false).label("Bluetooth").build(k).key("switch-off"),
                    Switch::new(false).label("Airplane mode").disabled(true).build(k).key("switch-disabled"),
                ],
            ),
            specimen(
                t,
                "radios",
                "Radio group",
                vec![
                    RadioGroup::new()
                        .label("Appearance")
                        .item(RadioItem::new("Light", false))
                        .item(RadioItem::new("Dark", true))
                        .item(RadioItem::new("Match the system", false))
                        .build(k)
                        .key("radio-group"),
                ],
            ),
        ],
    );
    let ranges = specimens(
        "range-rows",
        vec![
            specimen(t, "slider", "Slider", vec![Slider::new("volume", 0.6).label("Volume").width(SLIDER_W).build(k).key("slider-volume")]),
            specimen(
                t,
                "segments",
                "Segments",
                vec![SegmentedControl::new(&["Day", "Week", "Month"], Some(1)).label("Range").build(k).key("segmented-range")],
            ),
            specimen(
                t,
                "select",
                "Select",
                vec![
                    Select::new("select-theme", &["OpenCode", "Solarized", "Nord"])
                        .current(Some("OpenCode"))
                        .label("Theme")
                        .appearance(SelectAppearance::Field)
                        .width(SELECT_W)
                        .build(k, layer)
                        .key("select-theme-field"),
                ],
            ),
        ],
    );
    page(
        t,
        "choices",
        "Choices",
        "Checkboxes, radios, switches, sliders, segments and selects: rune-kit's own controls, in the theme's kit.",
        vec![section(t, "section-toggles", "On, off and one of", toggles), section(t, "section-ranges", "Ranges and lists", ranges)],
    )
}
