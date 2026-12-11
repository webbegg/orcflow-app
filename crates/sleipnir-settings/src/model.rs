use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

pub const ZOOM_MIN: f32 = 0.5;
pub const ZOOM_MAX: f32 = 2.0;

/// The interface family when none is set (Rune's default sans slot).
pub const DEFAULT_SANS: &str = "Inter";
/// The code family when none is set (Rune's default mono slot).
pub const DEFAULT_MONO: &str = "ui-monospace";

/// The CSS family lists for Rune's sans and mono slots: a custom face first, the default after
/// it as the fallback.
pub fn families(s: &Settings) -> (String, String) {
    let list = |custom: &str, base: &str| {
        // Quoted, with what would end the quote or start another family removed.
        let name: String = custom.chars().filter(|c| !matches!(c, '"' | ',' | '\\')).collect();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { base.to_owned() } else { format!("\"{name}\", {base}") }
    };
    (list(&s.ui_font, DEFAULT_SANS), list(&s.code_font, DEFAULT_MONO))
}

/// Defines a stored enum: variants, their JSON names, and a tolerant `parse` (unknown → default).
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $s:literal),+ $(,)? } default $d:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$vm])* $v,)+ }
        impl Default for $name {
            fn default() -> Self { $name::$d }
        }
        impl $name {
            pub const ALL: &[$name] = &[$($name::$v),+];
            pub fn name(self) -> &'static str { match self { $($name::$v => $s),+ } }
            pub fn parse(s: Option<&str>) -> Self {
                match s { $(Some($s) => $name::$v,)+ _ => $name::$d }
            }
        }
    };
}

choice! {
    /// Light or dark: follow the system, or force one.
    Scheme { System = "system", Light = "light", Dark = "dark" } default System
}

choice! {
    /// Animations: follow the system's reduce-motion setting, or force it on or off. Off by
    /// default: the app animates even where the OS asks to reduce motion.
    ReduceMotion { System = "system", On = "on", Off = "off" } default Off
}

choice! {
    /// Where something floating sits in the window: the key hints, the toasts.
    Corner {
        BottomRight = "bottom-right",
        BottomCenter = "bottom-center",
        BottomLeft = "bottom-left",
        TopRight = "top-right",
        TopLeft = "top-left",
    } default BottomRight
}

/// Where the card listing the keys that go on (after the leader) sits.
pub type KeyHints = Corner;

/// How long a toast stays when nothing says otherwise.
pub const TOAST_SECS: u32 = 4;
/// The longest a toast may be set to stay; `0` keeps it until it's closed.
pub const TOAST_SECS_MAX: u32 = 60;

impl Scheme {
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Scheme::System => system_dark,
            Scheme::Light => false,
            Scheme::Dark => true,
        }
    }
}

impl ReduceMotion {
    pub fn resolve(self, system: bool) -> bool {
        match self {
            ReduceMotion::System => system,
            ReduceMotion::On => true,
            ReduceMotion::Off => false,
        }
    }
}

/// Every preference the app stores. Flat; one JSON object on disk with camelCase keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub scheme: Scheme,
    /// Theme id; `None` uses the default theme.
    pub theme: Option<String>,
    /// Interface font family; empty uses the default.
    pub ui_font: String,
    /// Code font family; empty uses the default.
    pub code_font: String,
    pub zoom: f32,
    pub reduce_motion: ReduceMotion,
    /// Locale id; `None` follows the system.
    pub language: Option<String>,
    /// Whether the sidebar starts open.
    pub sidebar_on_launch: bool,
    /// Whether windows keep the OS's title bar instead of the app's own; read when a window opens.
    /// On GNOME Wayland the compositor draws none, so this keeps winit's grey bar instead
    /// (`sleipnir_shell`'s `shell::chrome` has the limits of the frame it replaces).
    pub system_titlebar: bool,
    /// The commands last run from the palette, newest first.
    pub recent_commands: Vec<String>,
    /// The key "leader" stands for in shortcuts ("leader b"), as tmux's prefix.
    pub leader_key: String,
    /// Where the hint for keys in turn shows.
    pub key_hints: KeyHints,
    /// Where toasts stack.
    pub toast_spot: Corner,
    /// Seconds a toast stays, at most [`TOAST_SECS_MAX`]; `0` keeps it until it's closed.
    pub toast_secs: u32,
    /// Command id → keybind spec ("mod+shift+b"; "none" unbinds). Only overrides are stored.
    pub keybinds: BTreeMap<String, String>,
    /// Ids of plugins the user turned off.
    pub plugins_disabled: BTreeSet<String>,
    /// Installed plugins the user approved: id → the digest of the code they approved.
    pub plugins_trusted: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scheme: Scheme::System,
            theme: None,
            ui_font: String::new(),
            code_font: String::new(),
            zoom: 1.0,
            reduce_motion: ReduceMotion::Off,
            language: None,
            sidebar_on_launch: true,
            system_titlebar: false,
            recent_commands: Vec::new(),
            leader_key: "ctrl+a".to_owned(),
            key_hints: KeyHints::BottomRight,
            toast_spot: Corner::BottomRight,
            toast_secs: TOAST_SECS,
            keybinds: BTreeMap::new(),
            plugins_disabled: BTreeSet::new(),
            plugins_trusted: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn to_json(&self) -> Value {
        json!({
            "scheme": self.scheme.name(),
            "theme": self.theme,
            "uiFont": self.ui_font,
            "codeFont": self.code_font,
            // Widening f32 to f64 would write 0.9 as 0.8999999761581421.
            "zoom": (f64::from(self.zoom) * 100.0).round() / 100.0,
            "reduceMotion": self.reduce_motion.name(),
            "language": self.language,
            "sidebarOnLaunch": self.sidebar_on_launch,
            "systemTitlebar": self.system_titlebar,
            "recentCommands": self.recent_commands,
            "leaderKey": self.leader_key,
            "keyHints": self.key_hints.name(),
            "toastSpot": self.toast_spot.name(),
            "toastSecs": self.toast_secs,
            "keybinds": self.keybinds,
            "pluginsDisabled": self.plugins_disabled,
            "pluginsTrusted": self.plugins_trusted,
        })
    }

    /// Reads whatever is usable: a missing or malformed field keeps its default, so old and
    /// hand-edited files always load.
    pub fn from_json(v: &Value) -> Self {
        let d = Settings::default();
        let str_of = |k: &str| v.get(k).and_then(Value::as_str);
        let opt_str = |k: &str| str_of(k).filter(|s| !s.is_empty()).map(str::to_owned);
        let keybinds = string_map(v, "keybinds");
        let plugins_disabled = v
            .get("pluginsDisabled")
            .and_then(Value::as_array)
            .map(|ids| ids.iter().filter_map(|id| Some(id.as_str()?.to_owned())).collect())
            .unwrap_or_default();
        Self {
            scheme: Scheme::parse(str_of("scheme")),
            theme: opt_str("theme"),
            ui_font: str_of("uiFont").unwrap_or_default().to_owned(),
            code_font: str_of("codeFont").unwrap_or_default().to_owned(),
            zoom: v.get("zoom").and_then(Value::as_f64).filter(|z| z.is_finite()).map_or(d.zoom, |z| (z as f32).clamp(ZOOM_MIN, ZOOM_MAX)),
            reduce_motion: ReduceMotion::parse(str_of("reduceMotion")),
            language: opt_str("language"),
            sidebar_on_launch: v.get("sidebarOnLaunch").and_then(Value::as_bool).unwrap_or(d.sidebar_on_launch),
            system_titlebar: v.get("systemTitlebar").and_then(Value::as_bool).unwrap_or(d.system_titlebar),
            recent_commands: v
                .get("recentCommands")
                .and_then(Value::as_array)
                .map(|ids| ids.iter().filter_map(|id| Some(id.as_str()?.to_owned())).collect())
                .unwrap_or_default(),
            leader_key: opt_str("leaderKey").unwrap_or(d.leader_key),
            key_hints: KeyHints::parse(str_of("keyHints")),
            toast_spot: Corner::parse(str_of("toastSpot")),
            toast_secs: v.get("toastSecs").and_then(Value::as_u64).map_or(d.toast_secs, |n| n.min(u64::from(TOAST_SECS_MAX)) as u32),
            keybinds,
            plugins_disabled,
            plugins_trusted: string_map(v, "pluginsTrusted"),
        }
    }
}

/// The string-valued entries of the object at `key`; anything else in it is dropped.
fn string_map(v: &Value, key: &str) -> BTreeMap<String, String> {
    let entries = v.get(key).and_then(Value::as_object);
    entries.map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect()).unwrap_or_default()
}
