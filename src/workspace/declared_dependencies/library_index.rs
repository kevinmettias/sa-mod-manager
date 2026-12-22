//! Indexes over the imported library: its mod configs, matchable candidates, declared ecosystem ids and provider versions.

use crate::model::{ModConfigJson, ProfileJson};
use crate::parsing::read_mod_config_json;
use crate::reporting::state_directory;
use crate::workspace::{MatchableMod, matchable_for};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The provider's version for `dependency_id`, read from metadata of the same
/// ecosystem. The ecosystem id is the primary match (a package can declare
/// several ids); the library id is the fallback when the provider document does
/// not name the dependency itself.
pub(super) fn provider_version<'a>(
    versions: &'a [ProviderVersion],
    format: crate::model::MetadataFormat,
    dependency_id: &str,
    provider_id: &str,
) -> Option<&'a str>
{
    // Only the chosen provider's own declaration counts: another library mod
    // declaring the same id (an old disabled copy, a duplicate import) may
    // carry a different version, and comparing it hid or invented mismatches.
    let dependency_id = dependency_id.to_ascii_lowercase();
    let declared_by_provider = versions.iter().find(|row| {
        row.format == format && row.mod_id == provider_id && row.id == dependency_id
    });
    if let Some(row) = declared_by_provider
    {
        return Some(row.version.as_str());
    }
    let by_mod = versions
        .iter()
        .find(|row| row.format == format && row.mod_id == provider_id);
    return by_mod.map(|row| row.version.as_str());
}

pub(super) fn library_configs(game_root: &Path) -> Vec<ModConfigJson>
{
    let mut configs = Vec::new();
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("mods")) else {
        return configs;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if let Ok(config) = read_mod_config_json(&entry.path().join("mod.json"))
        {
            configs.push(config);
        }
    }
    // Directory order is not specified by the filesystem; sort so which of two
    // mods that declare the same id is chosen as the provider is deterministic.
    configs.sort_by(|left, right| left.id.cmp(&right.id));
    return configs;
}

/// The ecosystem ids each library mod's metadata declares: who a mod is, as
/// its own package says, whatever its library id.
pub(super) fn declared_ecosystem_ids(library: &[ModConfigJson]) -> BTreeMap<String, BTreeSet<String>>
{
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for config in library
    {
        let ids: BTreeSet<String> = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.id.as_deref())
            .map(str::to_ascii_lowercase)
            .collect();
        if !ids.is_empty()
        {
            declared.insert(config.id.clone(), ids);
        }
    }
    return declared;
}

/// One metadata document's own version for one of its declared ids.
pub(super) struct ProviderVersion
{
    pub(super) format: crate::model::MetadataFormat,
    /// The ecosystem id the document declares, lowercased for matching.
    pub(super) id: String,
    /// The manager's library id for the package carrying the document.
    pub(super) mod_id: String,
    pub(super) version: String,
}

/// Every imported mod plus any profile member whose config is missing, so a
/// disabled provider still matches by id.
pub(super) fn library_matchable(profile: &ProfileJson, library: &[ModConfigJson]) -> Vec<MatchableMod>
{
    let mut matchable: Vec<MatchableMod> = library
        .iter()
        .map(|config| matchable_for(&config.id, Some(config)))
        .collect();
    for entry in &profile.mods
    {
        if !matchable.iter().any(|candidate| candidate.id == entry.id)
        {
            let matchable_for_value = matchable_for(&entry.id, None);
            matchable.push(matchable_for_value);
        }
    }
    return matchable;
}

pub(super) fn provider_versions(library: &[ModConfigJson]) -> Vec<ProviderVersion>
{
    let mut versions = Vec::new();
    for config in library
    {
        for metadata in &config.package_metadata
        {
            let Some(id) = &metadata.id else
            {
                continue;
            };
            let Some(version) = &metadata.version else
            {
                continue;
            };
            versions.push(ProviderVersion {
                format: metadata.format,
                id: id.to_ascii_lowercase(),
                mod_id: config.id.clone(),
                version: version.clone(),
            });
        }
    }
    return versions;
}
