use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlacesConfig {
    pub show_devices: bool,
    pub entries: Vec<PlaceEntrySpec>,
    pub remotes: Vec<RemoteSpec>,
}

/// One saved SSH/SFTP server. Nothing is mounted until the operator picks it
/// in the Servers list; the fields are only what sshfs needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RemoteSpec {
    pub title: String,
    pub host: String,
    pub path: String,
    pub port: Option<u16>,
    pub icon: Option<String>,
}

impl Default for PlacesConfig {
    fn default() -> Self {
        Self {
            show_devices: true,
            entries: vec![
                PlaceEntrySpec::builtin(BuiltinPlace::Home),
                PlaceEntrySpec::builtin(BuiltinPlace::Desktop),
                PlaceEntrySpec::builtin(BuiltinPlace::Documents),
                PlaceEntrySpec::builtin(BuiltinPlace::Downloads),
                PlaceEntrySpec::builtin(BuiltinPlace::Pictures),
                PlaceEntrySpec::builtin(BuiltinPlace::Music),
                PlaceEntrySpec::builtin(BuiltinPlace::Videos),
                PlaceEntrySpec::builtin(BuiltinPlace::Root),
                PlaceEntrySpec::builtin(BuiltinPlace::Trash),
            ],
            remotes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BuiltinPlace {
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    Root,
    Trash,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PlaceEntrySpec {
    Builtin {
        place: BuiltinPlace,
        icon: Option<String>,
    },
    Custom {
        title: String,
        path: PathBuf,
        icon: Option<String>,
    },
}

#[derive(Deserialize, Default)]
pub(super) struct PlacesConfigOverride {
    show_devices: Option<bool>,
    entries: Option<Vec<toml::Value>>,
    #[serde(default, rename = "remote")]
    remotes: Vec<RemoteSpecOverride>,
}

#[derive(Deserialize)]
pub(super) struct RemoteSpecOverride {
    title: Option<String>,
    host: Option<String>,
    path: Option<String>,
    port: Option<u16>,
    icon: Option<String>,
}

impl PlacesConfig {
    pub(super) fn from_override(overrides: PlacesConfigOverride, defaults: &Self) -> Self {
        let mut resolved = defaults.clone();
        if let Some(show_devices) = overrides.show_devices {
            resolved.show_devices = show_devices;
        }
        if let Some(entries) = overrides.entries {
            resolved.entries = entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| {
                    PlaceEntrySpec::from_toml_value(entry, &format!("places.entries[{index}]"))
                })
                .collect();
        }
        resolved.remotes = overrides
            .remotes
            .into_iter()
            .enumerate()
            .filter_map(|(index, remote)| remote.into_spec(&format!("places.remote[{index}]")))
            .collect();
        resolved
    }
}

impl RemoteSpecOverride {
    fn into_spec(self, field_name: &str) -> Option<RemoteSpec> {
        let title = self.title?.trim().to_string();
        let host = self.host?.trim().to_string();
        if title.is_empty() || host.is_empty() {
            eprintln!("filesquirrel: {field_name}: title and host are required; skipping entry");
            return None;
        }
        let path = self
            .path
            .map(|path| path.trim().to_string())
            .filter(|path| !path.is_empty())
            .unwrap_or_else(|| "/".to_string());
        Some(RemoteSpec {
            title,
            host,
            path,
            port: self.port,
            icon: self
                .icon
                .map(|icon| icon.trim().to_string())
                .filter(|icon| !icon.is_empty()),
        })
    }
}

impl PlaceEntrySpec {
    fn builtin(place: BuiltinPlace) -> Self {
        Self::Builtin { place, icon: None }
    }

    fn from_toml_value(value: &toml::Value, field_name: &str) -> Option<Self> {
        match value {
            toml::Value::String(name) => BuiltinPlace::parse(name).map(Self::builtin),
            toml::Value::Table(table) => {
                let icon = parse_place_icon(table.get("icon"), field_name);
                if let Some(builtin) = table.get("builtin") {
                    let Some(name) = builtin
                        .as_str()
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                    else {
                        eprintln!(
                            "filesquirrel: {field_name}: builtin places require a non-empty string builtin name; \
                             skipping entry"
                        );
                        return None;
                    };
                    let place = BuiltinPlace::parse(name)?;
                    if table.contains_key("title") || table.contains_key("path") {
                        eprintln!(
                            "filesquirrel: {field_name}: builtin places only support {{ builtin, icon }}; \
                             ignoring extra fields"
                        );
                    }
                    return Some(Self::Builtin { place, icon });
                }

                let title = table
                    .get("title")
                    .and_then(toml::Value::as_str)
                    .map(str::trim)
                    .filter(|title| !title.is_empty());
                let Some(title) = title else {
                    eprintln!(
                        "filesquirrel: {field_name}: custom places require a non-empty string title; \
                         skipping entry"
                    );
                    return None;
                };

                let path = table
                    .get("path")
                    .and_then(toml::Value::as_str)
                    .map(str::trim)
                    .filter(|path| !path.is_empty());
                let Some(path) = path else {
                    eprintln!(
                        "filesquirrel: {field_name}: custom places require a non-empty string path; \
                         skipping entry"
                    );
                    return None;
                };

                match expand_custom_place_path(path) {
                    Ok(path) => Some(Self::Custom {
                        title: title.to_string(),
                        path,
                        icon,
                    }),
                    Err(error) => {
                        eprintln!("filesquirrel: {field_name}: {error}; skipping entry");
                        None
                    }
                }
            }
            _ => {
                eprintln!(
                    "filesquirrel: {field_name}: expected a built-in name, {{ builtin, icon? }}, or \
                     {{ title, path, icon? }} object; skipping entry"
                );
                None
            }
        }
    }
}

fn parse_place_icon(value: Option<&toml::Value>, field_name: &str) -> Option<String> {
    let value = value?;
    match value {
        toml::Value::String(icon) => {
            let icon = icon.trim();
            if icon.is_empty() {
                eprintln!(
                    "filesquirrel: {field_name}: icon must be a non-empty string; using default"
                );
                None
            } else {
                Some(icon.to_string())
            }
        }
        _ => {
            eprintln!("filesquirrel: {field_name}: icon must be a string; using default");
            None
        }
    }
}

impl BuiltinPlace {
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "home" => Some(Self::Home),
            "desktop" => Some(Self::Desktop),
            "documents" => Some(Self::Documents),
            "downloads" => Some(Self::Downloads),
            "pictures" => Some(Self::Pictures),
            "music" => Some(Self::Music),
            "videos" => Some(Self::Videos),
            "root" => Some(Self::Root),
            "trash" => Some(Self::Trash),
            _ => {
                eprintln!(
                    "filesquirrel: unknown places entry {name:?}; expected one of: \
                     home, desktop, documents, downloads, pictures, music, videos, root, trash \
                     (use semantic ids like \"downloads\", not localized folder names)"
                );
                None
            }
        }
    }
}

pub(super) fn expand_custom_place_path(path: &str) -> anyhow::Result<PathBuf> {
    let expanded = if path == "~" {
        crate::elevated_session::home_dir()
            .ok_or_else(|| anyhow::anyhow!("could not resolve home directory"))?
    } else if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        crate::elevated_session::home_dir()
            .ok_or_else(|| anyhow::anyhow!("could not resolve home directory"))?
            .join(rest)
    } else {
        PathBuf::from(path)
    };

    if !expanded.is_absolute() {
        anyhow::bail!("custom place paths must be absolute or start with ~/");
    }

    Ok(normalize_absolute_path(&expanded))
}

fn normalize_absolute_path(path: &Path) -> PathBuf {
    use std::path::Component;

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = normalized.pop();
            }
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}
