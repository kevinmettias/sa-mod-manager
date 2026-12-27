//! `compatibility.toml`: what content works in the game, and what has to be done by hand.

use super::{
    CompatRuleSpec, KnownFields, optional_bool_flag, optional_string_list, parse_known_fields,
    parse_relative_folders, required_text, validate_discovery_name, validate_folder_name,
};
use crate::prelude::*;

/// An extension a package's game cannot install by copying, and the external
/// tool that applies it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ManualPayloadRuleSpec
{
    pub extensions: Vec<String>,
    pub tool: String,
    pub reason: String,
}

/// A game's add-on pack layout: a pack is a folder that holds `archive`. Packs
/// copied under `official_folder` also need listing in `list_file`, so a copied
/// pack stays a manual step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AddonPacksSpec
{
    pub official_folder: String,
    /// File name of the archive in every pack folder.
    pub archive: String,
    /// Folder names that never name a pack, because every package may use them.
    pub placeholder_folders: Vec<String>,
    pub list_file: String,
    /// What the user has to do with a pack, with the placeholders of
    /// [`ADDON_MESSAGE_PLACEHOLDERS`].
    pub message: String,
}

/// What an add-on pack message may refer to.
const ADDON_MESSAGE_PLACEHOLDERS: [&str; 4] =
    ["{pack}", "{official_folder}", "{archive}", "{list_file}"];

impl AddonPacksSpec
{
    /// The message for one pack.
    pub fn message_for(&self, pack: &str) -> String
    {
        // The pack's name comes from the package, so it goes in last: a brace
        // in it is not a placeholder.
        return self
            .message
            .replace("{official_folder}", &self.official_folder)
            .replace("{archive}", &self.archive)
            .replace("{list_file}", &self.list_file)
            .replace("{pack}", pack);
    }
}

/// Asset family an extension belongs to (`texture`, `model`), for asset-level
/// composition and conflict grouping.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AssetFamilySpec
{
    pub family: String,
    pub extensions: Vec<String>,
}

/// A content risk rule a package declares in `compatibility.toml`'s
/// `[[content.risk]]`: an entry name, suffix or substring that warrants a
/// warning in an analyzed package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RiskRuleSpec
{
    pub id: String,
    pub names: Vec<String>,
    pub suffixes: Vec<String>,
    pub contains: Vec<String>,
    pub message: String,
    /// A package with a matching file at its top level is not imported at all.
    pub refuse_import: bool,
}

impl RiskRuleSpec
{
    pub fn matches(&self, lower_path: &str, file_name: &str) -> bool
    {
        return self.names.iter().any(|name| name == file_name)
            || self.suffixes.iter().any(|suffix| lower_path.ends_with(suffix.as_str()))
            || self.contains.iter().any(|fragment| lower_path.contains(fragment.as_str()));
    }
}

/// Content-rule data a package declares in `compatibility.toml`'s `[content]`
/// table: how the game loads loose overrides, whose folders overlay it,
/// which folder names select a game edition and which extensions form an asset
/// family.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub struct ContentRulesSpec
{
    pub loose_overlay_folder: Option<String>,
    pub loose_game_folders: Vec<String>,
    pub loose_extensions: Vec<String>,
    pub game_directories_below_root_only: bool,
    pub variant_folders: Vec<String>,
    /// Lowercased words that make a folder name one way to play this game or to
    /// install a mod for it, such as the name of a client, beside the words the
    /// host knows. Two words separated by a space match two words in a row.
    pub install_mode_words: Vec<String>,
    /// Folders whose whole content installs as one scripts root.
    pub script_folders: Vec<String>,
    /// Folders in which every subfolder is one mod.
    pub mod_root_folders: Vec<String>,
    /// What to tell the user when a package replaces content and offers no
    /// add-on version of it.
    pub replace_only_hint: Option<String>,
    pub is_64_bit: bool,
    pub asset_families: Vec<AssetFamilySpec>,
    pub loader_overlay_folders: Vec<String>,
    pub user_data_suffixes: Vec<String>,
    pub user_data_names: Vec<String>,
    pub user_data_prefixes: Vec<String>,
    /// File names the game's ModLoader-style data mergers combine by record.
    pub(crate) mergeable_files: Vec<String>,
    /// File suffixes (for example `.ide`) merged by record in ModLoader folders.
    pub(crate) mergeable_suffixes: Vec<String>,
    /// Loader data files read by name without record merging.
    pub(crate) override_only_loader_data: Vec<String>,
    /// Game-relative folders mapped to the extensions (no leading dot) a
    /// vanilla baseline tracks inside them.
    pub baseline_folders: std::collections::BTreeMap<String, Vec<String>>,
    /// Package-declared content risk rules applied during package analysis.
    pub risk_rules: Vec<RiskRuleSpec>,
    /// Lowercased file-name fragments that identify a plugin config file.
    pub plugin_config_names: Vec<String>,
    /// Lowercased path suffixes that identify a main-script replacement.
    pub script_replacement_suffixes: Vec<String>,
    /// Lowercased game-relative archive folder holding model replacements.
    pub image_replacement_folder: Option<String>,
    /// Lowercased file suffixes (with leading dot) holding model replacements.
    pub image_replacement_suffixes: Vec<String>,
    /// Lowercased suffixes of wholesale archive files a package replaces.
    pub wholesale_archive_suffixes: Vec<String>,
    /// Container archive extensions (no leading dot) a game edits as archives.
    pub archive_extensions: Vec<String>,
    /// Model/texture/asset extensions the loader streams by resource name.
    pub streamed_asset_extensions: Vec<String>,
    /// Extensions safe to hardlink or clone into a copy-on-write environment.
    pub linkable_extensions: Vec<String>,
    /// Extensions the game or a tool may rewrite, always copied in an environment.
    pub copy_only_extensions: Vec<String>,
    /// Extensions of data files written as text with one record to a line, so
    /// two copies can be compared line by line.
    pub text_data_extensions: Vec<String>,
    /// Extensions of further data files a readme can name as something to get.
    pub data_extensions: Vec<String>,
    /// Extensions the game or its loaders run as code, beside the script and
    /// plugin files that component rules name.
    pub executable_extensions: Vec<String>,
    /// Directories under a loader root that are the loader's own state, not user mods.
    pub loader_state_folders: Vec<String>,
}

/// Content compatibility and manual-step rules a package declares in
/// `compatibility.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CompatibilitySpec
{
    pub manual_payloads: Vec<ManualPayloadRuleSpec>,
    /// Files that are a whole package of another tool. One that somebody tries to import is refused
    /// with that tool's name, whatever game it is for.
    pub containers: Vec<ManualPayloadRuleSpec>,
    pub installer_package_extensions: Vec<String>,
    pub tool_step_extensions: Vec<String>,
    pub content: ContentRulesSpec,
    pub addon_packs: Option<AddonPacksSpec>,
    pub compatibility_rules: Vec<CompatRuleSpec>,
}

pub(super) fn optional_extension_vocabulary(table: &toml::Table, path: &Path, key: &str) -> Result<Vec<String>, String>
{
    let mut extensions = Vec::new();
    for value in optional_string_list(table, key)?
    {
        let normalized = value.trim().trim_start_matches('.').to_ascii_lowercase();
        if normalized.is_empty()
            || normalized.contains('/')
            || normalized.contains('\\')
            || !normalized.chars().all(|character| return character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!(
                "{} content `{key}` entry `{value}` must be a file extension without path separators",
                path.display()
            ));
        }
        if !extensions.contains(&normalized)
        {
            extensions.push(normalized);
        }
    }
    return Ok(extensions);
}

fn optional_content_patterns(
    table: &toml::Table,
    path: &Path,
    key: &str,
) -> Result<Vec<String>, String>
{
    let mut patterns = Vec::new();
    for value in optional_string_list(table, key)?
    {
        let lower = value.trim().to_ascii_lowercase();
        if lower.is_empty() || lower.contains('/') || lower.contains('\\')
        {
            return Err(format!(
                "{} content `{key}` entry `{value}` must be a file name or suffix",
                path.display()
            ));
        }
        if !patterns.contains(&lower)
        {
            patterns.push(lower);
        }
    }
    return Ok(patterns);
}

/// Folder names compared without regard to case, in the package's spelling.
fn optional_folder_names(table: &toml::Table, path: &Path, key: &str) -> Result<Vec<String>, String>
{
    let mut folders: Vec<String> = Vec::new();
    for folder in optional_string_list(table, key)?
    {
        validate_folder_name(&format!("content.{key}"), &folder)
            .map_err(|reason| return format!("{}: {reason}", path.display()))?;
        if !folders.iter().any(|known| return known.eq_ignore_ascii_case(&folder))
        {
            folders.push(folder);
        }
    }
    return Ok(folders);
}

/// Lowercased words separated by single spaces.
fn optional_folder_words(table: &toml::Table, path: &Path, key: &str) -> Result<Vec<String>, String>
{
    let mut entries = Vec::new();
    for entry in optional_string_list(table, key)?
    {
        let words: Vec<String> = entry.split_whitespace().map(str::to_ascii_lowercase).collect();
        let is_plain = words
            .iter()
            .all(|word| return word.chars().all(|character| return character.is_ascii_alphanumeric()));
        if !matches!(words.len(), 1 | 2) || !is_plain
        {
            return Err(format!(
                "{} content `{key}` entry `{entry}` must be one or two words of letters and digits",
                path.display()
            ));
        }
        let joined = words.join(" ");
        if !entries.contains(&joined)
        {
            entries.push(joined);
        }
    }
    return Ok(entries);
}

/// A sentence for the user: text on one line that is not empty.
fn single_line(text: &str, path: &Path, field: &str) -> Result<String, String>
{
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control)
    {
        return Err(format!("{} field `{field}` must be a non-empty single line", path.display()));
    }
    return Ok(trimmed.to_string());
}

/// Refuse the on/off fields that a list or a text states instead: read past,
/// they would leave a package without the rule its author switched on.
fn refuse_replaced_content_fields(table: &toml::Table, path: &Path) -> Result<(), String>
{
    for (field, instead) in [
        ("scripts_folder_root", "name the folders in `script_folders`, for example [\"scripts\"]"),
        ("mods_folder_mod_root", "name the folders in `mod_root_folders`, for example [\"Mods\"]"),
        ("add_on_delivery_support", "write what the user should read in `replace_only_hint`"),
    ]
    {
        if table.contains_key(field)
        {
            return Err(format!(
                "{} field `content.{field}` is not supported: {instead}",
                path.display()
            ));
        }
    }
    return Ok(());
}

fn parse_addon_packs(table: &toml::Table, path: &Path) -> Result<AddonPacksSpec, String>
{
    let in_file = |reason: String| return format!("{} addon_packs: {reason}", path.display());
    let official_folder = required_text(table, "official_folder")
        .map_err(in_file)?
        .replace('\\', "/")
        .trim_matches('/')
        .to_string();
    if official_folder.is_empty()
        || official_folder.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
    {
        return Err(format!(
            "{} addon_packs official_folder must be a relative game folder",
            path.display()
        ));
    }
    let archive = required_text(table, "archive").map_err(in_file)?.trim().to_string();
    validate_folder_name("archive", &archive).map_err(in_file)?;
    let list_file = required_text(table, "list_file").map_err(in_file)?.trim().to_string();
    validate_folder_name("list_file", &list_file).map_err(in_file)?;
    let placeholder_folders = optional_string_list(table, "placeholder_folders").map_err(in_file)?;
    for folder in &placeholder_folders
    {
        validate_folder_name("placeholder folder", folder).map_err(in_file)?;
    }
    let text = required_text(table, "message").map_err(in_file)?;
    let message = single_line(text, path, "addon_packs.message")?;
    let mut rest = message.clone();
    for placeholder in ADDON_MESSAGE_PLACEHOLDERS
    {
        rest = rest.replace(placeholder, "");
    }
    if rest.contains(['{', '}'])
    {
        return Err(format!(
            "{} addon_packs message has a brace that is no placeholder; the placeholders are {}",
            path.display(),
            ADDON_MESSAGE_PLACEHOLDERS.join(", ")
        ));
    }
    return Ok(AddonPacksSpec { official_folder, archive, placeholder_folders, list_file, message });
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["manual_payload", "container", "tool_steps", "content", "addon_packs"]),
    ("manual_payload", &["extensions", "tool", "reason"]),
    ("container", &["extensions", "tool", "reason"]),
    ("tool_steps", &["installer_extensions", "tool_step_extensions"]),
    (
        "content",
        &[
            "loose_overlay_folder", "loose_game_folders", "loose_extensions",
            "game_directories_below_root_only", "is_64_bit", "script_folders", "mod_root_folders",
            "install_mode_words", "replace_only_hint", "variant_folders",
            "loader_overlay_folders", "user_data_suffixes", "user_data_names",
            "user_data_prefixes", "mergeable_files", "mergeable_suffixes",
            "override_only_loader_data", "baseline", "asset_family", "risk", "plugin_config_names",
            "script_replacement_suffixes", "image_replacement_suffixes",
            "wholesale_archive_suffixes", "archive_extensions", "streamed_asset_extensions",
            "linkable_extensions", "copy_only_extensions", "text_data_extensions",
            "data_extensions", "executable_extensions", "loader_state_folders",
            "image_replacement_folder", "scripts_folder_root", "mods_folder_mod_root",
            "add_on_delivery_support",
        ],
    ),
    ("content.asset_family", &["family", "extensions"]),
    ("content.risk", &["id", "message", "names", "suffixes", "contains", "refuse_import"]),
    ("addon_packs", &["official_folder", "archive", "list_file", "placeholder_folders", "message"]),
];

/// The tables called `name`, each for the files of some extensions that another tool applies.
fn parse_payload_rules(root: &toml::Table, path: &Path, name: &str) -> Result<Vec<ManualPayloadRuleSpec>, String>
{
    let mut rules = Vec::new();
    let mut seen_extensions: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if let Some(entries) = root.get(name)
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `{name}` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} {name} entries must be tables", path.display()));
            };
            let extensions = optional_string_list(table, "extensions")?;
            if extensions.is_empty()
            {
                return Err(format!("{} {name} must declare extensions", path.display()));
            }
            let mut normalized = Vec::with_capacity(extensions.len());
            for extension in extensions
            {
                let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                if lower.is_empty()
                    || lower.len() > 24
                    || !lower
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                {
                    return Err(format!(
                        "{} {name} extension `{extension}` is not a file extension",
                        path.display()
                    ));
                }
                if !seen_extensions.insert(lower.clone())
                {
                    return Err(format!(
                        "{} {name} extension `{lower}` is declared twice",
                        path.display()
                    ));
                }
                normalized.push(lower);
            }
            let tool = required_text(table, "tool")?.trim().to_string();
            if tool.is_empty()
            {
                return Err(format!("{} {name} tool must not be empty", path.display()));
            }
            let reason = required_text(table, "reason")?.trim().to_string();
            if reason.is_empty()
            {
                return Err(format!("{} {name} reason must not be empty", path.display()));
            }
            rules.push(ManualPayloadRuleSpec {
                extensions: normalized,
                tool,
                reason,
            });
        }
    }
    return Ok(rules);
}

pub(super) fn parse_compatibility_spec(path: &Path) -> Result<CompatibilitySpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let manual_payloads = parse_payload_rules(&root, path, "manual_payload")?;
    let containers = parse_payload_rules(&root, path, "container")?;
    let mut installer_package_extensions = Vec::new();
    let mut tool_step_extensions = Vec::new();
    if let Some(value) = root.get("tool_steps")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `tool_steps` must be a table", path.display()));
        };
        for (key, target) in [
            ("installer_extensions", &mut installer_package_extensions),
            ("tool_step_extensions", &mut tool_step_extensions),
        ]
        {
            for extension in optional_string_list(table, key)?
            {
                let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                if lower.is_empty()
                    || lower.len() > 24
                    || !lower
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                {
                    return Err(format!(
                        "{} {key} entry `{extension}` is not a file extension",
                        path.display()
                    ));
                }
                target.push(lower);
            }
        }
    }
    let content = if let Some(value) = root.get("content")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `content` must be a table", path.display()));
        };
        refuse_replaced_content_fields(table, path)?;
        let loose_overlay_folder = match table.get("loose_overlay_folder")
        {
            None => None,
            Some(value) =>
            {
                let Some(folder) = value.as_str() else
                {
                    return Err(format!(
                        "{} field `content.loose_overlay_folder` must be a string",
                        path.display()
                    ));
                };
                let trimmed = folder.trim_matches('/');
                if trimmed.is_empty()
                    || trimmed.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
                {
                    return Err(format!(
                        "{} content loose_overlay_folder `{folder}` must be a relative folder",
                        path.display()
                    ));
                }
                Some(trimmed.to_string())
            }
        };
        let loose_game_folders = parse_relative_folders(table, "loose_game_folders", path)?;
        let mut loose_extensions = Vec::new();
        for extension in optional_string_list(table, "loose_extensions")?
        {
            let lower = extension.trim_start_matches('.').to_ascii_lowercase();
            if lower.is_empty()
                || lower.len() > 24
                || !lower
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
            {
                return Err(format!(
                    "{} content loose extension `{extension}` is not a file extension",
                    path.display()
                ));
            }
            loose_extensions.push(lower);
        }
        let bool_field = |key: &str| -> Result<bool, String> {
            table.get(key).map_or(Ok(false), |value| {
                value.as_bool().ok_or_else(|| {
                    format!("{} field `content.{key}` must be a boolean", path.display())
                })
            })
        };
        let game_directories_below_root_only = bool_field("game_directories_below_root_only")?;
        let is_64_bit = bool_field("is_64_bit")?;
        let script_folders = optional_folder_names(table, path, "script_folders")?;
        let mod_root_folders = optional_folder_names(table, path, "mod_root_folders")?;
        let install_mode_words = optional_folder_words(table, path, "install_mode_words")?;
        let replace_only_hint = if table.contains_key("replace_only_hint")
        {
            let text = required_text(table, "replace_only_hint")
                .map_err(|reason| return format!("{} content: {reason}", path.display()))?;
            Some(single_line(text, path, "content.replace_only_hint")?)
        }
        else
        {
            None
        };
        let mut variant_folders = Vec::new();
        for folder in optional_string_list(table, "variant_folders")?
        {
            validate_discovery_name("variant folder", &folder)?;
            variant_folders.push(folder.to_ascii_lowercase());
        }
        let mut loader_overlay_folders = Vec::new();
        // domain-vocabulary: allow: package policy schema field name
        for folder in optional_string_list(table, "loader_overlay_folders")?
        {
            // domain-vocabulary: allow: package policy schema field name
            validate_discovery_name("loader overlay folder", &folder)?;
            loader_overlay_folders.push(folder.to_ascii_lowercase());
        }
        let mut user_data_suffixes = Vec::new();
        for suffix in optional_string_list(table, "user_data_suffixes")?
        {
            let lower = suffix.to_ascii_lowercase();
            if !lower.starts_with('.') || lower.len() < 2 || lower.contains('/') || lower.contains('\\')
            {
                return Err(format!(
                    "{} content user_data_suffix `{suffix}` must be a file suffix like `.set`",
                    path.display()
                ));
            }
            user_data_suffixes.push(lower);
        }
        let mut user_data_names = Vec::new();
        for name in optional_string_list(table, "user_data_names")?
        {
            validate_discovery_name("user data file", &name)?;
            user_data_names.push(name.to_ascii_lowercase());
        }
        let mut user_data_prefixes = Vec::new();
        for prefix in optional_string_list(table, "user_data_prefixes")?
        {
            if prefix.is_empty()
                || prefix.len() > 64
                || !prefix
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-' || character == '.')
            {
                return Err(format!(
                    "{} content user_data_prefix `{prefix}` is not a file prefix",
                    path.display()
                ));
            }
            user_data_prefixes.push(prefix.to_ascii_lowercase());
        }
        let mut mergeable_files = Vec::new();
        for name in optional_string_list(table, "mergeable_files")?
        {
            validate_discovery_name("mergeable resource file", &name)?;
            mergeable_files.push(name.to_ascii_lowercase());
        }
        let mut mergeable_suffixes = Vec::new();
        for suffix in optional_string_list(table, "mergeable_suffixes")?
        {
            let lower = suffix.to_ascii_lowercase();
            if !lower.starts_with('.') || lower.len() < 2 || lower.contains('/') || lower.contains('\\')
            {
                return Err(format!(
                    "{} content mergeable_suffix `{suffix}` must be a file suffix like `.ide`",
                    path.display()
                ));
            }
            mergeable_suffixes.push(lower);
        }
        let mut override_only_loader_data = Vec::new();
        for name in optional_string_list(table, "override_only_loader_data")?
        {
            validate_discovery_name("override-only loader data file", &name)?;
            override_only_loader_data.push(name.to_ascii_lowercase());
        }
        let mut baseline_folders = std::collections::BTreeMap::new();
        let mut seen_baseline_folders: BTreeSet<String> = BTreeSet::new();
        if let Some(value) = table.get("baseline")
        {
            let Some(baseline) = value.as_table() else
            {
                return Err(format!("{} field `content.baseline` must be a table", path.display()));
            };
            for (folder, extensions) in baseline
            {
                validate_folder_name("baseline folder", folder)?;
                if !seen_baseline_folders.insert(folder.to_ascii_lowercase())
                {
                    return Err(format!(
                        "{} content.baseline folder `{folder}` is declared more than once",
                        path.display()
                    ));
                }
                let Some(extensions) = extensions.as_array() else
                {
                    return Err(format!(
                        "{} content.baseline `{folder}` must be an array of extensions",
                        path.display()
                    ));
                };
                let mut normalized = Vec::new();
                for extension in extensions
                {
                    let Some(extension) = extension.as_str() else
                    {
                        return Err(format!(
                            "{} content.baseline `{folder}` extensions must be strings",
                            path.display()
                        ));
                    };
                    let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                    if lower.is_empty()
                        || lower.len() > 24
                        || !lower.chars().all(|character| {
                            character.is_ascii_alphanumeric() || character == '_' || character == '-'
                        })
                    {
                        return Err(format!(
                            "{} content baseline extension `{extension}` is not a file extension",
                            path.display()
                        ));
                    }
                    if !normalized.contains(&lower)
                    {
                        normalized.push(lower);
                    }
                }
                baseline_folders.insert(folder.clone(), normalized);
            }
        }
        let mut asset_families = Vec::new();
        let mut seen_asset_families: BTreeSet<String> = BTreeSet::new();
        let mut asset_extension_owners: BTreeMap<String, String> = BTreeMap::new();
        if let Some(entries) = table.get("asset_family")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!(
                    "{} field `content.asset_family` must be an array of tables",
                    path.display()
                ));
            };
            for entry in entries
            {
                let Some(entry) = entry.as_table() else
                {
                    return Err(format!(
                        "{} content.asset_family entries must be tables",
                        path.display()
                    ));
                };
                let family = required_text(entry, "family")?.trim().to_ascii_lowercase();
                if family.is_empty()
                    || !family
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
                {
                    return Err(format!(
                        "{} asset family `{family}` is not a short identifier",
                        path.display()
                    ));
                }
                if !seen_asset_families.insert(family.clone())
                {
                    return Err(format!(
                        "{} asset family `{family}` is declared twice",
                        path.display()
                    ));
                }
                let mut extensions = Vec::new();
                for extension in optional_string_list(entry, "extensions")?
                {
                    let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                    if lower.is_empty()
                        || lower.len() > 24
                        || !lower
                            .chars()
                            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                    {
                        return Err(format!(
                            "{} asset family extension `{extension}` is not a file extension",
                            path.display()
                        ));
                    }
                    if let Some(other) = asset_extension_owners.get(&lower)
                    {
                        return Err(format!(
                            "{} asset family extension `{lower}` is declared by both `{other}` and `{family}`",
                            path.display()
                        ));
                    }
                    asset_extension_owners.insert(lower.clone(), family.clone());
                    extensions.push(lower);
                }
                if extensions.is_empty()
                {
                    return Err(format!(
                        "{} asset family `{family}` must declare extensions",
                        path.display()
                    ));
                }
                asset_families.push(AssetFamilySpec { family, extensions });
            }
        }
        let mut risk_rules = Vec::new();
        if let Some(entries) = table.get("risk")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!(
                    "{} field `content.risk` must be an array of tables",
                    path.display()
                ));
            };
            let mut seen_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for entry in entries
            {
                let Some(entry) = entry.as_table() else
                {
                    return Err(format!(
                        "{} content.risk entries must be tables",
                        path.display()
                    ));
                };
                let id = required_text(entry, "id")?.trim().to_string();
                if id.is_empty()
                    || !id
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
                {
                    return Err(format!(
                        "{} content risk `{id}` is not a short identifier",
                        path.display()
                    ));
                }
                if !seen_ids.insert(id.clone())
                {
                    return Err(format!(
                        "{} content risk `{id}` is declared twice",
                        path.display()
                    ));
                }
                let message = required_text(entry, "message")?.trim().to_string();
                if message.is_empty()
                {
                    return Err(format!(
                        "{} content risk `{id}` must declare a message",
                        path.display()
                    ));
                }
                let names: Vec<String> = optional_string_list(entry, "names")?
                    .into_iter()
                    .map(|name| name.trim().to_ascii_lowercase())
                    .filter(|name| !name.is_empty())
                    .collect();
                let suffixes: Vec<String> = optional_string_list(entry, "suffixes")?
                    .into_iter()
                    .map(|suffix| suffix.trim().to_ascii_lowercase())
                    .filter(|suffix| !suffix.is_empty())
                    .collect();
                let contains: Vec<String> = optional_string_list(entry, "contains")?
                    .into_iter()
                    .map(|fragment| fragment.trim().to_ascii_lowercase())
                    .filter(|fragment| !fragment.is_empty())
                    .collect();
                if names.is_empty() && suffixes.is_empty() && contains.is_empty()
                {
                    return Err(format!(
                        "{} content risk `{id}` must declare names, suffixes or contains",
                        path.display()
                    ));
                }
                let refuse_import = optional_bool_flag(entry, "refuse_import")
                    .map_err(|reason| return format!("{} content risk `{id}`: {reason}", path.display()))?;
                risk_rules.push(RiskRuleSpec {
                    id,
                    names,
                    suffixes,
                    contains,
                    message,
                    refuse_import,
                });
            }
        }
        let plugin_config_names = optional_content_patterns(table, path, "plugin_config_names")?;
        let script_replacement_suffixes =
            optional_content_patterns(table, path, "script_replacement_suffixes")?;
        let image_replacement_suffixes =
            optional_content_patterns(table, path, "image_replacement_suffixes")?;
        let wholesale_archive_suffixes =
            optional_content_patterns(table, path, "wholesale_archive_suffixes")?;
        let archive_extensions = optional_extension_vocabulary(table, path, "archive_extensions")?;
        let streamed_asset_extensions =
            optional_extension_vocabulary(table, path, "streamed_asset_extensions")?;
        let linkable_extensions =
            optional_extension_vocabulary(table, path, "linkable_extensions")?;
        let copy_only_extensions =
            optional_extension_vocabulary(table, path, "copy_only_extensions")?;
        let text_data_extensions =
            optional_extension_vocabulary(table, path, "text_data_extensions")?;
        let data_extensions = optional_extension_vocabulary(table, path, "data_extensions")?;
        let executable_extensions =
            optional_extension_vocabulary(table, path, "executable_extensions")?;
        let mut loader_state_folders = Vec::new();
        for folder in optional_string_list(table, "loader_state_folders")?
        {
            validate_folder_name("loader state folder", &folder)?;
            loader_state_folders.push(folder.to_ascii_lowercase());
        }
        let image_replacement_folder = match table.get("image_replacement_folder")
        {
            None => None,
            Some(value) =>
            {
                let Some(folder) = value.as_str() else
                {
                    return Err(format!(
                        "{} field `content.image_replacement_folder` must be a string",
                        path.display()
                    ));
                };
                let trimmed = folder.replace('\\', "/");
                let trimmed = trimmed.trim_matches('/').to_ascii_lowercase();
                if trimmed.is_empty()
                    || trimmed
                        .split('/')
                        .any(|part| part.is_empty() || part == ".." || part == ".")
                {
                    return Err(format!(
                        "{} content image_replacement_folder `{folder}` must be a relative folder",
                        path.display()
                    ));
                }
                Some(trimmed)
            }
        };
        ContentRulesSpec {
            loose_overlay_folder,
            loose_game_folders,
            loose_extensions,
            game_directories_below_root_only,
            variant_folders,
            install_mode_words,
            script_folders,
            mod_root_folders,
            replace_only_hint,
            is_64_bit,
            asset_families,
            loader_overlay_folders,
            user_data_suffixes,
            user_data_names,
            user_data_prefixes,
            mergeable_files,
            mergeable_suffixes,
            override_only_loader_data,
            baseline_folders,
            risk_rules,
            plugin_config_names,
            script_replacement_suffixes,
            image_replacement_folder,
            image_replacement_suffixes,
            wholesale_archive_suffixes,
            archive_extensions,
            streamed_asset_extensions,
            linkable_extensions,
            copy_only_extensions,
            text_data_extensions,
            data_extensions,
            executable_extensions,
            loader_state_folders,
        }
    }
    else
    {
        ContentRulesSpec::default()
    };
    let addon_packs = if let Some(value) = root.get("addon_packs")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `addon_packs` must be a table", path.display()));
        };
        Some(parse_addon_packs(table, path)?)
    }
    else
    {
        None
    };
    if manual_payloads.is_empty()
        && containers.is_empty()
        && installer_package_extensions.is_empty()
        && tool_step_extensions.is_empty()
        && content == ContentRulesSpec::default()
        && addon_packs.is_none()
    {
        return Err(format!(
            "{} declares no manual payload rules, containers, tool steps, content rules or add-on pack layout",
            path.display()
        ));
    }
    return Ok(CompatibilitySpec {
        manual_payloads,
        containers,
        installer_package_extensions,
        tool_step_extensions,
        content,
        addon_packs,
        compatibility_rules: Vec::new(),
    });
}

#[cfg(test)]
mod tests;
