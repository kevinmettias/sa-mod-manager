//! `saves.toml`: where the game keeps its saves and how they are named.

use super::{
    KnownFields, optional_string_list, parse_extensible_strategy, parse_folder_list,
    parse_folder_segments, parse_known_fields, parse_string_pairs, required_text,
    validate_discovery_name,
};
use crate::prelude::*;

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["saves"]),
    (
        "saves",
        &[
            "strategy", "documents_folders", "variant", "local_app_data_folder", "steam_app_id",
            "suffixes", "digit_prefixes", "digit_prefix_suffixes", "snapshot_extra_files",
            "snapshot_extra_patterns", "snapshot_directories", "snapshot_exclude_files",
            "snapshot_exclude_patterns", "game_tree_user_data_folders", "recursive",
        ],
    ),
    ("saves.variant", &["variant", "folders"]),
];

pub(super) fn parse_saves_spec(path: &Path) -> Result<SaveSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("saves").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [saves] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            table,
            "saves",
            &crate::strategies::SaveStrategy::ALL,
            crate::strategies::SaveStrategy::id,
            crate::strategies::SaveStrategy::Custom,
        )?
        .unwrap_or(crate::strategies::SaveStrategy::RuleScan),
    );
    let documents_folders = if table.contains_key("documents_folders")
    {
        parse_folder_list(table, "documents_folders")?
    }
    else
    {
        Vec::new()
    };
    let mut variant_documents_folders = Vec::new();
    let mut variant_owners: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = table.get("variant")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `variant` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("saves.variant entries must be tables".to_string());
            };
            let variant = required_text(entry, "variant")?.to_string();
            let normalized = variant.to_ascii_lowercase();
            if !variant_owners.insert(normalized)
            {
                return Err(format!("saves variant `{variant}` is declared more than once"));
            }
            let folders = parse_folder_list(entry, "folders")?;
            variant_documents_folders.push((variant, folders));
        }
    }
    let local_app_data_folder = if table.contains_key("local_app_data_folder")
    {
        Some(parse_folder_segments(
            "local_app_data_folder",
            table.get("local_app_data_folder"),
        )?)
    }
    else
    {
        None
    };
    let steam_app_id = if table.contains_key("steam_app_id")
    {
        let Some(value) = table.get("steam_app_id").and_then(toml::Value::as_str) else
        {
            return Err("field `steam_app_id` must be a string".to_string());
        };
        if value.is_empty() || !value.chars().all(|character| character.is_ascii_digit())
        {
            return Err(format!("steam_app_id `{value}` is not a number"));
        }
        Some(value.to_string())
    }
    else
    {
        None
    };
    let suffixes = optional_string_list(table, "suffixes")?;
    for suffix in &suffixes
    {
        if !suffix.starts_with('.') || suffix.len() < 2 || suffix.contains('/') || suffix.contains('\\')
        {
            return Err(format!("save suffix `{suffix}` must be a file extension like `.sv7`"));
        }
    }
    let digit_prefixes = optional_string_list(table, "digit_prefixes")?;
    for prefix in &digit_prefixes
    {
        if prefix.is_empty()
            || !prefix
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("save digit prefix `{prefix}` must be letters, digits, `_` or `-`"));
        }
    }
    let digit_prefix_suffixes = parse_string_pairs(table, "digit_prefix_suffixes")?;
    for (prefix, suffix) in &digit_prefix_suffixes
    {
        if prefix.is_empty()
            || !prefix
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("save digit prefix `{prefix}` must be letters, digits, `_` or `-`"));
        }
        if !suffix.starts_with('.') || suffix.len() < 2
        {
            return Err(format!("save digit suffix `{suffix}` must be a file extension like `.b`"));
        }
    }
    let snapshot_extra_files = optional_string_list(table, "snapshot_extra_files")?;
    for file in &snapshot_extra_files
    {
        validate_discovery_name("snapshot file", file)?;
    }
    let snapshot_extra_patterns = optional_string_list(table, "snapshot_extra_patterns")?;
    for pattern in &snapshot_extra_patterns
    {
        if pattern.is_empty()
            || pattern.contains('/')
            || pattern.contains('\\')
            || pattern.contains(':')
            || pattern.contains("..")
            || pattern.matches('*').count() > 1
        {
            return Err(format!(
                "snapshot pattern `{pattern}` must be one file name with at most one `*`"
            ));
        }
    }
    let snapshot_directories = optional_string_list(table, "snapshot_directories")?;
    for directory in &snapshot_directories
    {
        validate_discovery_name("snapshot directory", directory)?;
    }
    let snapshot_exclude_files = optional_string_list(table, "snapshot_exclude_files")?;
    for file in &snapshot_exclude_files
    {
        validate_discovery_name("snapshot exclude file", file)?;
    }
    let snapshot_exclude_patterns = optional_string_list(table, "snapshot_exclude_patterns")?;
    for pattern in &snapshot_exclude_patterns
    {
        if pattern.is_empty()
            || pattern.contains('/')
            || pattern.contains('\\')
            || pattern.contains(':')
            || pattern.contains("..")
            || pattern.matches('*').count() > 1
        {
            return Err(format!(
                "snapshot exclude pattern `{pattern}` must be one file name with at most one `*`"
            ));
        }
    }
    let game_tree_user_data_folders = optional_string_list(table, "game_tree_user_data_folders")?;
    for folder in &game_tree_user_data_folders
    {
        let segments: Vec<&str> = folder.split('/').collect();
        if folder.is_empty()
            || folder.contains('\\')
            || folder.contains(':')
            || segments
                .iter()
                .any(|segment| segment.is_empty() || *segment == "." || *segment == "..")
        {
            return Err(format!(
                "game-tree user data folder `{folder}` must be a relative folder inside the game tree"
            ));
        }
    }
    // A custom strategy names the saves itself, so it needs no rules beside it.
    let is_named_by_plugin = matches!(strategy, Some(crate::strategies::SaveStrategy::Custom(_)));
    if !is_named_by_plugin
        && suffixes.is_empty()
        && digit_prefixes.is_empty()
        && digit_prefix_suffixes.is_empty()
        && snapshot_extra_files.is_empty()
        && snapshot_extra_patterns.is_empty()
        && snapshot_directories.is_empty()
        && documents_folders.is_empty()
        && variant_documents_folders.is_empty()
        && local_app_data_folder.is_none()
        && steam_app_id.is_none()
        && game_tree_user_data_folders.is_empty()
    {
        return Err(
            "saves capability must declare save locations, save name rules or snapshot inclusions"
                .to_string(),
        );
    }
    let recursive = table
        .get("recursive")
        .map_or(Ok(true), |value| {
            value
                .as_bool()
                .ok_or_else(|| "field `recursive` must be a boolean".to_string())
        })?;
    return Ok(SaveSpec {
        strategy,
        strategy_plugin: None,
        documents_folders,
        variant_documents_folders,
        local_app_data_folder,
        steam_app_id,
        suffixes: suffixes.into_iter().map(|suffix| suffix.to_ascii_lowercase()).collect(),
        digit_prefixes: digit_prefixes.into_iter().map(|prefix| prefix.to_ascii_lowercase()).collect(),
        digit_prefix_suffixes: digit_prefix_suffixes
            .into_iter()
            .map(|(prefix, suffix)| (prefix.to_ascii_lowercase(), suffix.to_ascii_lowercase()))
            .collect(),
        snapshot_extra_files,
        snapshot_extra_patterns: snapshot_extra_patterns
            .into_iter()
            .map(|pattern| pattern.to_ascii_lowercase())
            .collect(),
        snapshot_directories: snapshot_directories
            .into_iter()
            .map(|directory| directory.to_ascii_lowercase())
            .collect(),
        snapshot_exclude_files: snapshot_exclude_files
            .into_iter()
            .map(|file| file.to_ascii_lowercase())
            .collect(),
        snapshot_exclude_patterns: snapshot_exclude_patterns
            .into_iter()
            .map(|pattern| pattern.to_ascii_lowercase())
            .collect(),
        game_tree_user_data_folders,
        recursive,
    });
}
