//! `plugin.json`.

use serde_json::Value;

/// The plugin API this build speaks. A manifest asking for a newer one is refused.
pub const API: u32 = 1;

const MAX_ID: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// Lowercase words of letters, digits and '-', joined by '.': `acme.clock`.
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// The module that runs first, relative to the folder: `init.js` by default, or `init.ts`
    /// in a folder that has only that (see [`crate::read_dir`]).
    pub entry: String,
    /// Whether the manifest names `entry`; a named one is never swapped for another.
    pub entry_named: bool,
    /// The plugin API it was written for.
    pub api: u32,
    /// What it may reach outside the app, each once, in the order asked. Part of the code the
    /// user approves: `plugin.json` is in the digest.
    pub permissions: Vec<Permission>,
}

impl Manifest {
    pub fn has(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }
}

/// Something outside the app a plugin may reach once its manifest asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    /// `ctx.ListWindows()`: every app's open windows, with their titles.
    Windows,
}

impl Permission {
    pub const ALL: [Permission; 1] = [Permission::Windows];

    /// Its name in `plugin.json`.
    pub fn name(self) -> &'static str {
        match self {
            Permission::Windows => "windows",
        }
    }

    pub fn parse(name: &str) -> Option<Permission> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// Not a JSON object.
    Json,
    Id,
    /// Missing or blank.
    Name,
    /// Missing or blank.
    Version,
    /// Not a `.js` or `.ts` path inside the folder.
    Entry,
    /// Asks for a newer API than [`API`].
    Api(u64),
    /// `permissions` isn't a list of names, or names one this build doesn't know.
    Permission(String),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManifestError::Json => f.write_str("plugin.json is not a JSON object"),
            ManifestError::Id => f.write_str("\"id\" must be lowercase words joined by dots"),
            ManifestError::Name => f.write_str("\"name\" is missing"),
            ManifestError::Version => f.write_str("\"version\" is missing"),
            ManifestError::Entry => f.write_str("\"entry\" must be a .js or .ts file inside the plugin"),
            ManifestError::Api(n) => write!(f, "needs plugin API {n}; this build has {API}"),
            ManifestError::Permission(name) => {
                let known: Vec<&str> = Permission::ALL.iter().map(|p| p.name()).collect();
                let known = known.join(", ");
                if name.is_empty() {
                    write!(f, "\"permissions\" must be a list of names ({known})")
                } else {
                    write!(f, "asks for permission {name:?}, which this build doesn't have (it has: {known})")
                }
            }
        }
    }
}

pub fn parse_manifest(json: &str) -> Result<Manifest, ManifestError> {
    let value: Value = serde_json::from_str(json).map_err(|_| ManifestError::Json)?;
    let obj = value.as_object().ok_or(ManifestError::Json)?;
    let text = |key: &str| obj.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());

    let id = obj.get("id").and_then(Value::as_str).filter(|id| valid_id(id)).ok_or(ManifestError::Id)?;
    let name = text("name").ok_or(ManifestError::Name)?;
    let version = text("version").ok_or(ManifestError::Version)?;
    let entry = match obj.get("entry") {
        None => DEFAULT_ENTRY,
        Some(v) => v.as_str().filter(|e| valid_entry(e)).ok_or(ManifestError::Entry)?,
    };
    let api = match obj.get("api") {
        None => API,
        Some(v) => {
            let n = v.as_u64().ok_or(ManifestError::Api(0))?;
            if n == 0 || n > u64::from(API) {
                return Err(ManifestError::Api(n));
            }
            n as u32
        }
    };
    let mut permissions = Vec::new();
    if let Some(v) = obj.get("permissions") {
        let names = v.as_array().ok_or_else(|| ManifestError::Permission(String::new()))?;
        for name in names {
            let name = name.as_str().ok_or_else(|| ManifestError::Permission(String::new()))?;
            let p = Permission::parse(name).ok_or_else(|| ManifestError::Permission(name.chars().take(MAX_ID).collect()))?;
            if !permissions.contains(&p) {
                permissions.push(p);
            }
        }
    }
    Ok(Manifest {
        id: id.to_owned(),
        name: name.to_owned(),
        version: version.to_owned(),
        description: text("description").unwrap_or_default().to_owned(),
        entry: entry.to_owned(),
        entry_named: obj.contains_key("entry"),
        api,
        permissions,
    })
}

/// One lowercase word (`a-z`, digits, `-`). No dots: a plugin's commands are `<id>.<name>`, so a
/// dotted id would be a namespace inside another plugin's.
fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    id.len() <= MAX_ID
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The entry of a manifest that names none.
pub const DEFAULT_ENTRY: &str = "init.js";
/// The entry of a manifest that names none, in a folder without [`DEFAULT_ENTRY`].
pub const DEFAULT_ENTRY_TS: &str = "init.ts";

/// Whether `path` is a script module: JavaScript or TypeScript, not a `.d.ts` declaration.
pub fn is_script(path: &str) -> bool {
    path.ends_with(".js") || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}

fn valid_entry(entry: &str) -> bool {
    is_script(entry)
        && !entry.contains('\\')
        && entry.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}
