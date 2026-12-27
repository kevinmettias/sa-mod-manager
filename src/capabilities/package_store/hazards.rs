//! `hazards.toml`: content that is known to break the game.

use super::{
    KnownFields, optional_string_list, parse_known_fields, required_text,
    validate_relative_destination,
};
use crate::prelude::*;

/// One content hazard detector a package declares for its game in
/// `hazards.toml`. Rules examine the profile's deploying content and the game
/// root; `message` is rendered with `{count}`, `{providers}` and `{sample}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HazardRuleSpec
{
    pub(crate) id: String,
    // typed-selection: kind
    pub(crate) kind: HazardRuleKind,
    pub(crate) message: String,
    pub(crate) path: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) loaders: Vec<String>,
    pub(crate) when_loaders_present: Vec<String>,
    pub(crate) folders: Vec<String>,
    pub(crate) marker_files: Vec<String>,
    pub(crate) marker_dirs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct HazardsSpec
{
    pub(crate) rules: Vec<HazardRuleSpec>,
}

fn optional_hazard_text(
    table: &toml::Table,
    id: &str,
    key: &str,
) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("hazard rule `{id}` field `{key}` must be a string"));
    };
    return Ok(Some(text.replace('\\', "/")));
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["rule"]),
    (
        "rule",
        &[
            "id", "kind", "message", "path", "prefix", "suffix", "loaders", "when_loaders_present",
            "marker_files", "marker_dirs", "folders",
        ],
    ),
];

pub(super) fn parse_hazards_spec(path: &Path) -> Result<HazardsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let entries = match root.get("rule")
    {
        None => return Ok(HazardsSpec { rules: Vec::new() }),
        Some(value) =>
        {
            let Some(entries) = value.as_array() else
            {
                return Err(format!("{} field `rule` must be an array of tables", path.display()));
            };
            entries
        }
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a rule that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        PackageId::parse(&id).map_err(|reason| format!("hazard rule id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("hazard rule `{id}` is declared twice"));
        }
        let kind_text = required_text(table, "kind")?;
        let Some(kind) = HazardRuleKind::from_id(kind_text) else
        {
            return Err(format!("hazard rule `{id}` has unknown kind `{kind_text}`"));
        };
        let message = required_text(table, "message")?.to_string();
        if message.trim().is_empty()
        {
            return Err(format!("hazard rule `{id}` has an empty message"));
        }
        let path = optional_hazard_text(table, &id, "path")?;
        if let Some(relative) = &path
        {
            validate_relative_destination("hazard rule path", relative)?;
            if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
            {
                return Err(format!("hazard rule `{id}` path must name a file"));
            }
        }
        let prefix = optional_hazard_text(table, &id, "prefix")?;
        if let Some(prefix) = &prefix
        {
            validate_relative_destination("hazard rule prefix", prefix)?;
            if prefix.is_empty()
            {
                return Err(format!("hazard rule `{id}` prefix must not be empty"));
            }
        }
        let suffix = optional_hazard_text(table, &id, "suffix")?;
        if let Some(suffix) = &suffix
            && suffix.is_empty()
        {
            return Err(format!("hazard rule `{id}` suffix must not be empty"));
        }
        let list_field = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let normalized = value.replace('\\', "/");
                validate_relative_destination("hazard rule entry", &normalized)?;
                if normalized.trim_matches('/').is_empty() || normalized.trim_matches('/') == "."
                {
                    return Err(format!(
                        "hazard rule `{id}` field `{key}` must name a file or folder"
                    ));
                }
                values.push(normalized);
            }
            return Ok(values);
        };
        let loaders = list_field("loaders")?;
        let when_loaders_present = list_field("when_loaders_present")?;
        let marker_files = list_field("marker_files")?;
        let marker_dirs = list_field("marker_dirs")?;
        let mut folders = Vec::new();
        for folder in optional_string_list(table, "folders")?
        {
            let normalized = folder.replace('\\', "/");
            let trimmed = normalized.trim_end_matches('/');
            if !trimmed.is_empty()
            {
                validate_relative_destination("hazard rule folder", trimmed)?;
            }
            folders.push(trimmed.to_string());
        }
        match kind
        {
            HazardRuleKind::ProvidersFile | HazardRuleKind::ReplacedFile =>
            {
                if path.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `path`", kind.id()));
                }
            }
            HazardRuleKind::ReplacedSuffix =>
            {
                if suffix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `suffix`", kind.id()));
                }
            }
            HazardRuleKind::MissingLoader =>
            {
                if prefix.is_some() == suffix.is_some()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `missing-loader` requires exactly one of `prefix` and `suffix`"
                    ));
                }
                if loaders.is_empty()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `missing-loader` requires `loaders`"
                    ));
                }
            }
            HazardRuleKind::DuplicateLoaders =>
            {
                if loaders.len() < 2
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `duplicate-loaders` requires two or more `loaders`"
                    ));
                }
            }
            HazardRuleKind::LayeredOverlay =>
            {
                if prefix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `prefix`", kind.id()));
                }
            }
            HazardRuleKind::FolderRequiresPatch =>
            {
                if prefix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `prefix`", kind.id()));
                }
                if marker_files.is_empty() && marker_dirs.is_empty()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `{}` requires `marker_files` or `marker_dirs`",
                        kind.id()
                    ));
                }
            }
        }
        rules.push(HazardRuleSpec {
            id,
            kind,
            message,
            path,
            prefix,
            suffix,
            loaders,
            when_loaders_present,
            folders,
            marker_files,
            marker_dirs,
        });
    }
    return Ok(HazardsSpec { rules });
}
