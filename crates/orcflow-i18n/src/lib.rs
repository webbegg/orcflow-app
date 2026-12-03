//! Orcflow's UI strings. `locales/app/<id>.json` holds flat key → message catalogs; the build
//! turns them into one static catalog (`rune_i18n::codegen`), so a key that does not exist in
//! the source locale (`en`) fails the build where it is used.
//!
//! - [`t!`]: `t!("key")` is the current locale's `&'static str`; `t!("key", name = value)` a
//!   `String` with its `{{name}}`s filled in.
//! - [`key!`]: a key as a constant, for tables.
//! - [`set_locale`] switches every later lookup.

#![forbid(unsafe_code)]

include!(concat!(env!("OUT_DIR"), "/i18n.rs"));

pub use rune_i18n::{Key, LocaleInfo};

/// The translator every view reads.
pub static I18N: rune_i18n::I18n = rune_i18n::I18n::new(&CATALOG);

/// The message for a key, checked at compile time.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::I18N.text($crate::key!($key))
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::I18N.format($crate::key!($key), &[$((stringify!($name), &$value as &dyn ::core::fmt::Display)),+])
    };
}

/// A key as a constant, checked at compile time.
#[macro_export]
macro_rules! key {
    ($key:literal) => {{
        const KEY: $crate::Key = $crate::Key::named($crate::KEYS, $key);
        KEY
    }};
}

/// The message for a key named at run time (a plugin asking for one of the app's).
pub fn lookup(key: &str) -> Option<&'static str> {
    rune_i18n::find(KEYS, key).map(|_| I18N.text(Key::named(KEYS, key)))
}

/// The current locale.
pub fn locale() -> LocaleInfo {
    I18N.info()
}

/// Every locale the app ships, in the order the Language setting lists them.
pub fn locales() -> &'static [LocaleInfo] {
    I18N.locales()
}

/// Makes the locale with id `id` current. Returns whether it changed; an unknown id changes nothing.
pub fn set_locale(id: &str) -> bool {
    I18N.find_locale(id).is_some_and(|index| I18N.set_locale(index))
}

/// Which way a locale's text and the whole window run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}

/// The current locale's direction, from its `rtl` flag in `locales.json`.
pub fn direction() -> Direction {
    if locale().rtl() { Direction::Rtl } else { Direction::Ltr }
}

/// The id of the locale that best matches the system's preferred languages, else `en`.
pub fn detect() -> &'static str {
    let languages = rune_i18n::system_languages();
    locales()[I18N.negotiate(languages.iter().map(String::as_str))].id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_resolve_to_english_text() {
        assert_eq!(t!("command.sidebar.toggle"), "Toggle sidebar");
        assert_eq!(lookup("command.sidebar.toggle"), Some("Toggle sidebar"));
        assert_eq!(lookup("no.such.key"), None);
    }

    #[test]
    fn an_unknown_locale_changes_nothing() {
        assert!(!set_locale("xx"));
        assert_eq!(locale().id(), "en");
        assert_eq!(detect(), "en");
        assert_eq!(direction(), Direction::Ltr);
    }
}
