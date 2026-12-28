//! `infrastructure.toml`: the loaders and runtimes a modded install carries.

use super::{
    KnownFields, LoadedPackage, RuntimeDestinations, RuntimeGenerationSpec, RuntimePriorityScale, RuntimeProfilesSpec,
    optional_string_list, optional_text, parse_known_fields, required_text,
    runtime_generations, runtime_identity, runtime_settings, validate_relative_destination,
};
use crate::model::Severity;
use crate::prelude::*;

/// One runtime-layer presence check a package declares in `infrastructure.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InfrastructureCheckSpec
{
    pub label: String,
    pub path: String,
    /// Optional doctor finding severity (`error`, `warning` or `info`) when
    /// the check is missing.
    // typed-selection: missing_severity
    pub missing_severity: Option<Severity>,
}

/// The optional ASI-loader check: any installed marker proves the loader is
/// present, otherwise the checklist reports the default file as missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InfrastructureLoaderSpec
{
    pub label: String,
    pub default_path: String,
    pub markers: Vec<String>,
    pub provider_files: Vec<String>,
    pub requirement: String,
    pub search_folders: Vec<String>,
    pub missing_title: Option<String>,
}

/// The fields outside `[[runtime]]`, whose own mistakes are told with its name.
const FIELDS: &KnownFields = &[
    ("", &["check", "loader", "runtime", "script_hooks"]),
    ("check", &["label", "path", "missing_severity"]),
    (
        "loader",
        &[
            "label",
            "default",
            "markers",
            "provider_files",
            "requirement",
            "search_folders",
            "missing_title",
        ],
    ),
    ("runtime", &RUNTIME_FIELDS),
    ("runtime.priorities", &runtime_settings::PRIORITY_FIELDS),
    ("runtime.profiles", &runtime_settings::PROFILE_FIELDS),
    ("runtime.destinations", &runtime_generations::DESTINATION_ROLES),
    ("runtime.generation", &runtime_generations::GENERATION_FIELDS),
    ("runtime.generation.destinations", &runtime_generations::DESTINATION_ROLES),
];

const RUNTIME_FIELDS: [&str; 26] = [
    "name",
    "library",
    "folder",
    "kind",
    "capabilities",
    "load_roles",
    "missing_severity",
    "config_file",
    "log_file",
    "infrastructure_files",
    "priorities",
    "profiles",
    "plugins_folder",
    "modules_folder",
    "text_folder",
    "saves_folder",
    "destinations",
    "generation",
    "plugin_extension",
    "supported_game_versions",
    "blacklisted_plugins",
    "bundled_plugins",
    "opcode_database",
    "config_highlights",
    "script_version_labels",
    "script_version_default",
];

/// One runtime library whose ASI a deployed mod kind needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfrastructureRuntimeSpec
{
    pub name: String,
    /// The library file the game loads for this runtime.
    pub library: String,
    pub folder: String,
    // typed-selection: kind
    pub kind: RuntimeKind,
    /// The host mechanisms this runtime uses beyond presence checks.
    pub capabilities: Vec<RuntimeCapability>,
    /// The package has no `capabilities` for it, not even an empty list, and
    /// its kind implied none.
    pub(crate) lists_no_capabilities: bool,
    /// Component roles whose files the runtime loads from its folder.
    pub load_roles: Vec<String>,
    /// How serious the runtime's absence is on its own, before any mod needs it.
    pub missing_severity: Option<Severity>,
    /// How the runtime numbers its mod folders.
    pub priorities: RuntimePriorityScale,
    /// How it keeps named profiles in its config file, when it does.
    pub profiles: Option<RuntimeProfilesSpec>,
    /// The placement destinations its folders are. The four folders below count
    /// where none is named.
    pub destinations: RuntimeDestinations,
    /// Plugin folder relative to `folder`.
    pub plugins_folder: Option<String>,
    /// Modules folder relative to `folder`.
    pub modules_folder: Option<String>,
    /// Folder of the text its scripts show, relative to `folder`.
    pub text_folder: Option<String>,
    /// Folder of what its scripts save, relative to `folder`.
    pub saves_folder: Option<String>,
    /// The generations that exist of it.
    pub generations: Vec<RuntimeGenerationSpec>,
    /// File extension of its plugins (without dot).
    pub plugin_extension: Option<String>,
    /// The game builds it loads in, as a person names them.
    pub supported_game_versions: Option<String>,
    /// Plugin file names the runtime refuses to load.
    pub blacklisted_plugins: Vec<String>,
    /// Config file relative to `folder`.
    pub config_file: Option<String>,
    /// What its scripts' instructions are called, relative to `folder`.
    pub opcode_database: Option<String>,
    /// Plugin names the runtime ships, listed by the inventory checklist.
    pub bundled_plugins: Vec<String>,
    /// Runtime log file relative to `folder`.
    pub log_file: Option<String>,
    /// Runtime-owned files skipped from unmanaged overwrite reports.
    pub infrastructure_files: Vec<String>,
    /// Config keys whose values the runtime viewer highlights, with
    /// plain-language notes keyed by config key.
    pub config_highlights: std::collections::BTreeMap<String, String>,
    /// Script extension → runtime label for inventory output.
    pub script_version_labels: std::collections::BTreeMap<String, String>,
    /// Label used for a script extension without a specific version label.
    pub script_version_default: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InfrastructureSpec
{
    pub checks: Vec<InfrastructureCheckSpec>,
    pub loader: Option<InfrastructureLoaderSpec>,
    pub runtimes: Vec<InfrastructureRuntimeSpec>,
    pub script_hooks: Vec<String>,
}

impl InfrastructureSpec
{
    /// The one declared runtime with `capability`. More than one claiming
    /// runtime is an ambiguity, not a first-runtime win.
    // multi-match-resolution: runtime capability lookup
    pub fn runtime_with(&self, capability: RuntimeCapability) -> Option<&InfrastructureRuntimeSpec>
    {
        let mut found: Option<&InfrastructureRuntimeSpec> = None;
        for runtime in &self.runtimes
        {
            if runtime.capabilities.contains(&capability)
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(runtime);
            }
        }
        return found;
    }
}

pub(super) fn merge_infrastructure_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.infrastructure.is_some();
    let mut spec = resolved.infrastructure.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(infrastructure) = &dependency.infrastructure else
        {
            continue;
        };
        for check in &infrastructure.checks
        {
            if !spec.checks.contains(check)
            {
                spec.checks.push(check.clone());
            }
        }
        if spec.loader.is_none()
        {
            spec.loader = infrastructure.loader.clone();
        }
        for runtime in &infrastructure.runtimes
        {
            if !spec.runtimes.contains(runtime)
            {
                spec.runtimes.push(runtime.clone());
            }
        }
        for hook in &infrastructure.script_hooks
        {
            if !spec.script_hooks.contains(hook)
            {
                spec.script_hooks.push(hook.clone());
            }
        }
    }
    resolved.infrastructure = (declared
        || !spec.checks.is_empty()
        || spec.loader.is_some()
        || !spec.runtimes.is_empty()
        || !spec.script_hooks.is_empty())
    .then_some(spec);
}

pub(super) fn parse_infrastructure_spec(path: &Path) -> Result<InfrastructureSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let mut checks = Vec::new();
    if let Some(entries) = root.get("check")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `check` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} check entries must be tables", path.display()));
            };
            let label = required_text(table, "label")?.trim().to_string();
            let item_path = required_text(table, "path")?.trim().to_string();
            if label.is_empty() || item_path.is_empty()
            {
                return Err(format!("{} check label and path must not be empty", path.display()));
            }
            validate_relative_destination("infrastructure check", &item_path)?;
            let missing_severity = match table.get("missing_severity")
            {
                None => None,
                Some(value) =>
                {
                    let Some(severity) = value.as_str() else
                    {
                        return Err(format!("{} check `{label}` missing_severity must be a string", path.display()));
                    };
                    let Some(selected) = Severity::from_id(severity.trim()) else
                    {
                        return Err(format!(
                            "{} check `{label}` missing_severity `{severity}` must be error, warning or info",
                            path.display()
                        ));
                    };
                    Some(selected)
                }
            };
            checks.push(InfrastructureCheckSpec {
                label,
                path: item_path,
                missing_severity,
            });
        }
    }
    let loader = if let Some(value) = root.get("loader")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `loader` must be a table", path.display()));
        };
        let label = required_text(table, "label")?.trim().to_string();
        let default_path = required_text(table, "default")?.trim().to_string();
        let markers = optional_string_list(table, "markers")?;
        let provider_files = optional_string_list(table, "provider_files")?;
        let requirement = required_text(table, "requirement")?.trim().to_string();
        let search_folders = optional_string_list(table, "search_folders")?;
        let missing_title = table
            .get("missing_title")
            .and_then(toml::Value::as_str)
            .map(|title| title.trim().to_string())
            .filter(|title| !title.is_empty());
        if label.is_empty()
            || default_path.is_empty()
            || markers.is_empty()
            || requirement.is_empty()
            || search_folders.is_empty()
        {
            return Err(format!(
                "{} loader needs label, default, markers, requirement and search_folders",
                path.display()
            ));
        }
        Some(InfrastructureLoaderSpec {
            label,
            default_path,
            markers,
            provider_files,
            requirement,
            search_folders,
            missing_title,
        })
    }
    else
    {
        None
    };
    let mut runtimes = Vec::new();
    let mut runtime_owners = runtime_identity::RuntimeOwners::default();
    if let Some(entries) = root.get("runtime")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `runtime` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} runtime entries must be tables", path.display()));
            };
            let name = required_text(table, "name")?.trim().to_string();
            let library = required_text(table, "library")?.trim().to_string();
            let folder = required_text(table, "folder")?.trim().to_string();
            if name.is_empty() || library.is_empty() || folder.is_empty()
            {
                return Err(format!(
                    "{} runtime needs name, library, folder and kind",
                    path.display()
                ));
            }
            let named = |reason: String| return format!("{} runtime `{name}`: {reason}", path.display());
            validate_relative_destination(&format!("runtime {name} library"), &library)?;
            validate_relative_destination(&format!("runtime {name} folder"), &folder)?;
            let runtime_identity::RuntimeIdentity { kind, capabilities, load_roles, missing_severity } =
                runtime_identity::parse(path, table, &name)?;
            runtime_owners.claim(path, &name, &kind, &capabilities)?;
            let optional_rel = |key: &str| -> Result<Option<String>, String> {
                let Some(value) = table.get(key) else
                {
                    return Ok(None);
                };
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `{key}` must be a string",
                        path.display()
                    ));
                };
                let trimmed = text.trim();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} runtime `{name}` field `{key}` must not be empty",
                        path.display()
                    ));
                }
                validate_relative_destination(&format!("runtime {name} {key}"), trimmed)?;
                return Ok(Some(trimmed.to_string()));
            };
            let plugins_folder = optional_rel("plugins_folder")?;
            let modules_folder = optional_rel("modules_folder")?;
            if capabilities.contains(&RuntimeCapability::ScriptInventory)
                && (plugins_folder.is_none() || modules_folder.is_none())
            {
                return Err(format!(
                    "{} runtime `{name}` with capability `{}` needs plugins_folder and modules_folder",
                    path.display(),
                    RuntimeCapability::ScriptInventory
                ));
            }
            let priorities = runtime_settings::parse_priorities(table).map_err(named)?;
            let profiles = runtime_settings::parse_profiles(table).map_err(named)?;
            let destinations = runtime_generations::parse_destinations(table).map_err(named)?;
            let generations = runtime_generations::parse_generations(table).map_err(named)?;
            let plugin_extension = optional_text(table, "plugin_extension")
                .map_err(named)?
                .map(|extension| return extension.trim_start_matches('.').to_ascii_lowercase());
            let supported_game_versions = optional_text(table, "supported_game_versions").map_err(named)?;
            let mut blacklisted_plugins = Vec::new();
            for plugin in optional_string_list(table, "blacklisted_plugins")?
            {
                let lower = plugin.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` blacklisted_plugins entry `{plugin}` must be a file name",
                        path.display()
                    ));
                }
                if !blacklisted_plugins.contains(&lower)
                {
                    blacklisted_plugins.push(lower);
                }
            }
            let config_file = optional_rel("config_file")?;
            let opcode_database = optional_rel("opcode_database")?;
            let text_folder = optional_rel("text_folder")?;
            let saves_folder = optional_rel("saves_folder")?;
            let log_file = optional_rel("log_file")?;
            let mut infrastructure_files = Vec::new();
            for file in optional_string_list(table, "infrastructure_files")?
            {
                let lower = file.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` infrastructure_files entry `{file}` must be a file name",
                        path.display()
                    ));
                }
                if !infrastructure_files.contains(&lower)
                {
                    infrastructure_files.push(lower);
                }
            }
            let mut config_highlights = std::collections::BTreeMap::new();
            if let Some(value) = table.get("config_highlights")
            {
                let Some(map) = value.as_table() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `config_highlights` must be a table",
                        path.display()
                    ));
                };
                for (key, value) in map
                {
                    let Some(note) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` must be a string",
                            path.display()
                        ));
                    };
                    let key = key.trim();
                    let note = note.trim();
                    if key.is_empty()
                        || note.is_empty()
                        || key.chars().any(char::is_control)
                        || note.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` needs a key and single-line note",
                            path.display()
                        ));
                    }
                    if config_highlights.contains_key(key)
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` is declared more than once",
                            path.display()
                        ));
                    }
                    config_highlights.insert(key.to_string(), note.to_string());
                }
            }
            let mut script_version_labels = std::collections::BTreeMap::new();
            if let Some(value) = table.get("script_version_labels")
            {
                let Some(map) = value.as_table() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `script_version_labels` must be a table",
                        path.display()
                    ));
                };
                for (extension, value) in map
                {
                    let Some(label) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` must be a string",
                            path.display()
                        ));
                    };
                    let extension = extension.trim().trim_start_matches('.').to_ascii_lowercase();
                    let label = label.trim();
                    if extension.is_empty()
                        || label.is_empty()
                        || label.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` needs an extension and single-line label",
                            path.display()
                        ));
                    }
                    if script_version_labels.contains_key(&extension)
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` is declared more than once",
                            path.display()
                        ));
                    }
                    script_version_labels.insert(extension, label.to_string());
                }
            }
            let script_version_default = match table.get("script_version_default")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` field `script_version_default` must be a string",
                            path.display()
                        ));
                    };
                    let trimmed = text.trim();
                    if trimmed.is_empty() || trimmed.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` field `script_version_default` must be a single line",
                            path.display()
                        ));
                    }
                    Some(trimmed.to_string())
                }
            };
            let mut bundled_plugins = Vec::new();
            for plugin in optional_string_list(table, "bundled_plugins")?
            {
                let trimmed = plugin.trim();
                if trimmed.is_empty()
                    || trimmed.contains('/')
                    || trimmed.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` bundled_plugins entry `{plugin}` must be a plugin name",
                        path.display()
                    ));
                }
                if !bundled_plugins
                    .iter()
                    .any(|known: &String| known.eq_ignore_ascii_case(trimmed))
                {
                    bundled_plugins.push(trimmed.to_string());
                }
            }
            runtimes.push(InfrastructureRuntimeSpec {
                name,
                library,
                folder,
                kind,
                capabilities,
                lists_no_capabilities: !table.contains_key("capabilities"),
                load_roles,
                missing_severity,
                priorities,
                profiles,
                destinations,
                plugins_folder,
                modules_folder,
                text_folder,
                saves_folder,
                generations,
                plugin_extension,
                supported_game_versions,
                blacklisted_plugins,
                config_file,
                opcode_database,
                bundled_plugins,
                log_file,
                infrastructure_files,
                config_highlights,
                script_version_labels,
                script_version_default,
            });
        }
    }
    let script_hooks: Vec<String> = optional_string_list(&root, "script_hooks")?
        .into_iter()
        .map(|hook| hook.trim().to_string())
        .filter(|hook| !hook.is_empty())
        .collect();
    if checks.is_empty()
        && loader.is_none()
        && runtimes.is_empty()
        && script_hooks.is_empty()
    {
        return Err(format!("{} declares no infrastructure checks", path.display()));
    }
    return Ok(InfrastructureSpec {
        checks,
        loader,
        runtimes,
        script_hooks,
    });
}
