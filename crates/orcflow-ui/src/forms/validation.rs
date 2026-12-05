//! Validation: the rules a value must pass, and when to show what it failed.
//!
//! The rules are pure: [`first_error`] gives the message of the first rule a value fails. The
//! [`Validation`] the app keeps only remembers which fields were left (blurred) and whether the
//! form was submitted, so a field shows its error once the user is done with it, not while they
//! type its first letter:
//!
//! ```ignore
//! const EMAIL: &[(Rule, &str)] = &[(Rule::Required, "Enter an email"), (Rule::Check(has_at), "That's not an email")];
//! FormField::new("Email").error(s.form.error("email", &s.email.text, EMAIL)).control(input).build(t)
//! // on blur: s.form.touch("email"); on submit: s.form.submit(); if all_pass(&[(&s.email.text, EMAIL)]) { .. }
//! ```

/// One rule a value must pass. Every rule but [`Rule::Required`] lets an empty value through,
/// so an optional field may stay empty.
#[derive(Clone, Copy, Debug)]
pub enum Rule {
    /// Something other than spaces.
    Required,
    /// At least this many characters, spaces at either end not counted.
    MinChars(usize),
    /// At most this many characters, spaces at either end not counted.
    MaxChars(usize),
    /// The app's own test of the value.
    Check(fn(&str) -> bool),
}

impl Rule {
    /// Whether `value` passes.
    pub fn passes(self, value: &str) -> bool {
        let trimmed = value.trim();
        match self {
            Rule::Required => !trimmed.is_empty(),
            _ if trimmed.is_empty() => true,
            Rule::MinChars(n) => trimmed.chars().count() >= n,
            Rule::MaxChars(n) => trimmed.chars().count() <= n,
            Rule::Check(f) => f(value),
        }
    }
}

/// The message of the first of `rules` that `value` fails, or `None` when it passes them all.
pub fn first_error<'a>(value: &str, rules: &[(Rule, &'a str)]) -> Option<&'a str> {
    rules.iter().find(|(rule, _)| !rule.passes(value)).map(|(_, message)| *message)
}

/// Whether every value passes its rules: whether the form may be sent.
pub fn all_pass(fields: &[(&str, &[(Rule, &str)])]) -> bool {
    fields.iter().all(|(value, rules)| first_error(value, rules).is_none())
}

/// Which fields of a form show their errors: those the user has left, or all of them once the
/// form was submitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Validation {
    touched: Vec<String>,
    submitted: bool,
}

impl Validation {
    pub fn new() -> Self {
        Self::default()
    }

    /// The user left `field` (it lost focus): its error shows from now on.
    pub fn touch(&mut self, field: &str) {
        if !self.touched.iter().any(|f| f == field) {
            self.touched.push(field.to_owned());
        }
    }

    /// The user tried to send the form: every field's error shows.
    pub fn submit(&mut self) {
        self.submitted = true;
    }

    /// Back to a fresh form: no errors show.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether `field` shows its error.
    pub fn shown(&self, field: &str) -> bool {
        self.submitted || self.touched.iter().any(|f| f == field)
    }

    /// What `field` shows as its error: the first rule `value` fails, once the field is shown.
    pub fn error<'a>(&self, field: &str, value: &str, rules: &[(Rule, &'a str)]) -> Option<&'a str> {
        if self.shown(field) { first_error(value, rules) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_at(v: &str) -> bool {
        v.contains('@')
    }

    const EMAIL: &[(Rule, &str)] = &[(Rule::Required, "required"), (Rule::Check(has_at), "no @"), (Rule::MaxChars(12), "long")];
    const NICK: &[(Rule, &str)] = &[(Rule::MinChars(3), "short"), (Rule::MaxChars(5), "long")];

    #[test]
    fn forms_validation_required_refuses_empty_and_blank() {
        assert!(!Rule::Required.passes(""));
        assert!(!Rule::Required.passes("  \t"));
        assert!(Rule::Required.passes(" a "));
    }

    #[test]
    fn forms_validation_lengths_count_characters_not_bytes_or_edge_spaces() {
        assert!(Rule::MinChars(3).passes("añé"), "three characters, five bytes");
        assert!(!Rule::MinChars(3).passes(" ab "));
        assert!(Rule::MaxChars(2).passes(" ab "));
        assert!(!Rule::MaxChars(2).passes("abc"));
    }

    #[test]
    fn forms_validation_an_optional_empty_value_passes_every_other_rule() {
        for rule in [Rule::MinChars(3), Rule::MaxChars(0), Rule::Check(has_at)] {
            assert!(rule.passes(""), "{rule:?}");
            assert!(rule.passes("  "), "{rule:?}");
        }
        assert_eq!(first_error("", NICK), None);
    }

    #[test]
    fn forms_validation_first_error_is_the_first_rule_failed() {
        assert_eq!(first_error("", EMAIL), Some("required"));
        assert_eq!(first_error("ada", EMAIL), Some("no @"));
        assert_eq!(first_error("ada@lovelace.dev", EMAIL), Some("long"));
        assert_eq!(first_error("ada@x.dev", EMAIL), None);
        assert_eq!(first_error("ab", NICK), Some("short"));
        assert_eq!(first_error("anything", &[]), None);
    }

    #[test]
    fn forms_validation_all_pass_only_when_every_field_does() {
        assert!(all_pass(&[("ada@x.dev", EMAIL), ("", NICK)]));
        assert!(!all_pass(&[("ada@x.dev", EMAIL), ("ab", NICK)]));
        assert!(all_pass(&[]));
    }

    #[test]
    fn forms_validation_errors_show_once_the_field_is_left() {
        let mut v = Validation::new();
        assert_eq!(v.error("email", "", EMAIL), None, "not while the user hasn't been there");
        v.touch("email");
        v.touch("email");
        assert_eq!(v.error("email", "", EMAIL), Some("required"));
        assert_eq!(v.error("nick", "ab", NICK), None, "only the field left");
        assert_eq!(v.error("email", "ada@x.dev", EMAIL), None, "a fixed value shows nothing");
    }

    #[test]
    fn forms_validation_submit_shows_every_error_and_reset_hides_them() {
        let mut v = Validation::new();
        v.submit();
        assert!(v.shown("anything"));
        assert_eq!(v.error("nick", "ab", NICK), Some("short"));
        v.reset();
        assert!(!v.shown("nick"));
        assert_eq!(v, Validation::new());
    }
}
