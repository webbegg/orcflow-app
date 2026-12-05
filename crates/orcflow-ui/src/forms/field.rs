//! FormField: a label above any control, and a line below it for its help or its error.
//!
//! The line below is always there, at least one line tall, so a field doesn't push the form down
//! when a short error appears or goes away. Keep help and errors to one line at the field's width:
//! a longer one wraps rather than hide what is wrong, and then the form below moves. An error
//! takes the help's place, in the danger ink with a mark.
//!
//! The field names the group around its control and tells assistive technology the help or the
//! error. Give a kit control its red edge yourself: `TextInput::new(&edit).invalid(error.is_some())`.

use rune::{El, col, icon, row};

use crate::foundations::{SPACE, TextRole, Theme, Tone};
use crate::icons;

/// The mark before an error, as tall as the line's text.
pub const ERROR_ICON: f32 = 14.0;
/// What follows the label of a field that must be filled.
pub const REQUIRED_MARK: &str = "*";

/// `FormField::new("Email").help("We never share it").control(input).build(t)`.
pub struct FormField {
    label: String,
    help: Option<String>,
    error: Option<String>,
    required: bool,
    control: Option<El>,
}

impl FormField {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), help: None, error: None, required: false, control: None }
    }

    /// What to put in it, under it in the muted ink, while there is no error.
    pub fn help(mut self, s: impl Into<String>) -> Self {
        self.help = Some(s.into());
        self
    }

    /// What is wrong with the value, if anything ([`Validation::error`](super::validation::Validation::error)
    /// gives it once the field was left).
    pub fn error<T: Into<String>>(mut self, e: Option<T>) -> Self {
        self.error = e.map(Into::into);
        self
    }

    /// It must be filled: a mark after the label, and assistive technology says so.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// The control: a `TextInput`, a `Select`, a row of radios…
    pub fn control(mut self, c: El) -> Self {
        self.control = Some(c);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let line = t.font(TextRole::Description).line_height;
        let mut label =
            row().key("label").gap(SPACE.xxs).center_y().a11y_hidden().child(t.typeset(TextRole::Label, &self.label).color(t.text()).key("text"));
        if self.required {
            label = label.child(t.typeset(TextRole::Label, REQUIRED_MARK).key("required"));
        }
        let message = match (&self.error, &self.help) {
            (Some(e), _) => {
                let ink = t.tone(Tone::Danger).fg;
                row()
                    .gap(SPACE.xs)
                    .center_y()
                    .child(icon(&icons::CIRCLE_X, ERROR_ICON).key("error-icon").color(ink))
                    .child(t.typeset(TextRole::Description, e).color(ink).key("error").wrap())
            }
            (None, Some(h)) => row().child(t.typeset(TextRole::Description, h).key("help").wrap()),
            (None, None) => row(),
        };
        let description = self.error.as_deref().or(self.help.as_deref()).unwrap_or_default().to_owned();
        let mut field = col()
            .role("group")
            .label(self.label)
            .description(description)
            .required(self.required)
            .invalid(self.error.is_some())
            .w_full()
            .items_start()
            .gap(SPACE.sm)
            .child(label);
        if let Some(c) = self.control {
            field = field.child(c);
        }
        field.child(message.key("message").w_full().min_h(line).mt(-SPACE.xs).a11y_hidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside, mount};
    use rune::el;

    fn control() -> El {
        el().key("control").size(120.0, 28.0)
    }

    fn view(t: Theme<'static>) -> El {
        col()
            .gap(SPACE.lg)
            .child(FormField::new("Name").control(control()).build(t).key("plain"))
            .child(FormField::new("Email").help("We never share it").required().control(control()).build(t).key("help"))
            .child(FormField::new("Email").help("We never share it").error(Some("That's not an email")).control(control()).build(t).key("error"))
    }

    #[test]
    fn forms_field_names_its_group_and_tells_the_help_or_the_error() {
        let rt = mount(both()[0], view);
        let node = |key| a11y(&rt, key).unwrap_or_else(|| panic!("{key} is read"));
        let get = |key, field: &str| node(key).get(field).and_then(|v| v.as_str()).map(str::to_owned);
        assert_eq!((get("plain", "role"), get("plain", "name")), (Some("group".into()), Some("Name".into())));
        assert_eq!(get("help", "description").as_deref(), Some("We never share it"));
        assert_eq!(get("error", "description").as_deref(), Some("That's not an email"), "the error, not the help");
        assert!(node("help").get("states").is_some_and(|s| s.to_string().contains("required")), "{:?}", node("help"));
        assert!(node("error").get("states").is_some_and(|s| s.to_string().contains("invalid")), "{:?}", node("error"));
        assert!(!node("plain").get("states").is_some_and(|s| s.to_string().contains("invalid")));
    }

    #[test]
    fn forms_field_error_takes_the_helps_place_in_the_danger_ink() {
        for t in both() {
            let rt = mount(t, view);
            assert_eq!(inside(&rt, "help", "help").text_color, Some(t.muted()));
            let error = inside(&rt, "error", "error");
            assert_eq!(error.text_color, Some(t.tone(Tone::Danger).fg));
            assert_eq!(inside(&rt, "error", "error-icon").rect[2], ERROR_ICON);
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("help") && e.path.starts_with(&info(&rt, "error").path)));
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("error-icon") && e.path.starts_with(&info(&rt, "help").path)));
        }
    }

    #[test]
    fn forms_field_keeps_its_height_whether_it_shows_help_an_error_or_nothing() {
        for t in both() {
            let rt = mount(t, view);
            let h = |key| info(&rt, key).rect[3];
            assert_eq!(h("plain"), h("help"));
            assert_eq!(h("help"), h("error"), "an error appearing moves nothing below the field");
        }
    }

    #[test]
    fn forms_field_marks_a_required_label_and_stacks_label_control_message() {
        for t in both() {
            let rt = mount(t, view);
            assert_eq!(inside(&rt, "help", "required").text.as_deref(), Some(REQUIRED_MARK));
            assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("required") && e.path.starts_with(&info(&rt, "plain").path)));
            let (label, control, message) = (inside(&rt, "plain", "label"), inside(&rt, "plain", "control"), inside(&rt, "plain", "message"));
            assert_eq!(control.rect[1] - (label.rect[1] + label.rect[3]), SPACE.sm);
            assert_eq!(message.rect[1] - (control.rect[1] + control.rect[3]), SPACE.sm - SPACE.xs);
            assert_eq!(inside(&rt, "plain", "text").text_color, Some(t.text()));
        }
    }
}
