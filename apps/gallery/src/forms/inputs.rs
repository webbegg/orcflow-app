//! Inputs: text, long text and numbers, each in a FormField with its label above and its help
//! or error below.

use rune::{Cx, El, TextEdit, col};
use sleipnir_shell::App;
use sleipnir_ui::forms::{FormField, NumberField, NumberFieldState, TextArea, TextInput};
use sleipnir_ui::foundations::Theme;
use sleipnir_ui::palette::Pal;

use crate::page::{page, section, tiles};

/// A field's column: as wide as a form's, so the specimens wrap two or three to a row.
const FIELD_W: f32 = 280.0;

fn field(key: &str, f: FormField, t: Theme) -> El {
    col().key(key.to_owned()).w(FIELD_W).child(f.build(t))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let empty = TextEdit::new("");
    let filled = TextEdit::new("Ada Lovelace");
    let wrong = TextEdit::new("ada.lovelace");
    let text = tiles(
        "text-fields",
        vec![
            field("text-empty", FormField::new("Name").control(TextInput::new(&empty).placeholder("Your name").label("Name").build(t.k)), t),
            field(
                "text-help",
                FormField::new("Display name").help("Shown to your team").control(TextInput::new(&filled).label("Display name").build(t.k)),
                t,
            ),
            field(
                "text-error",
                FormField::new("Email")
                    .required()
                    .help("We never share it")
                    .error(Some("That's not an email: it has no @"))
                    .control(TextInput::new(&wrong).label("Email").invalid(true).build(t.k)),
                t,
            ),
        ],
    );
    let note = TextEdit::new("Ships the forms half of the UI library: fields, choices, pickers and settings rows.");
    let long = tiles(
        "long-fields",
        vec![field(
            "area",
            FormField::new("Release note")
                .help("A line or two; Markdown is kept as typed")
                .control(TextArea::new(&note).rows(3).label("Release note").build(t.k)),
            t,
        )],
    );
    let port = NumberFieldState::new(Some(8080.0));
    let ratio = NumberFieldState::new(Some(0.75));
    let numbers = tiles(
        "number-fields",
        vec![
            field("number-port", FormField::new("Port").control(NumberField::new(&port).integer().range(1.0..=65535.0).label("Port").build(t.k)), t),
            field(
                "number-ratio",
                FormField::new("Opacity")
                    .help("From 0 to 1")
                    .control(NumberField::new(&ratio).range(0.0..=1.0).step(0.05).decimals(2).label("Opacity").build(t.k)),
                t,
            ),
        ],
    );
    page(
        t,
        "inputs",
        "Inputs",
        "Text, numbers and fields: a label above, help or an error below, in a line that is always there so nothing moves when a short error appears.",
        vec![
            section(t, "section-text", "Text", text),
            section(t, "section-long", "Long text", long),
            section(t, "section-numbers", "Numbers", numbers),
        ],
    )
}
