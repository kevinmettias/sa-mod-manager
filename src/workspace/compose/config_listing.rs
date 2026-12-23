//! The key=value configs a profile deploys, listed with the winner's setting count for preset remixing.

use crate::planning::{
    IndexedMod,
    locate_source_for_target, parse_preset, is_winner_pattern_match,
};
use crate::prelude::{
    AppError, MAX_CONTROL_FILE_BYTES, is_system_metadata_name, read_text_any_encoding_capped,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use super::{profile_mods, profile_content_index};

/// One key=value config the profile deploys, with the winner's setting count —
/// the discovery list for preset remixing over any adapter's configs.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileConfig
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    pub(crate) settings: usize,
}

pub(crate) struct ConfigFilter<'a>
{
    pub(crate) pattern: Option<&'a str>,
    pub(crate) from_mod: Option<&'a str>,
}

pub(crate) fn list_profile_configs(
    game_root: &Path,
    profile: &str,
    filter: ConfigFilter<'_>,
) -> Result<Vec<ProfileConfig>, AppError>
{
    let mods = profile_mods(game_root, profile)?;
    let index = profile_content_index(game_root, profile, &mods)?;
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let mut configs = Vec::new();
    for entry in &index.entries
    {
        if !is_config_extension(&entry.target)
        {
            continue;
        }
        // A folder's desktop.ini is Windows metadata, not a mod setting.
        let file_name = entry.target.rsplit('/').next().unwrap_or(&entry.target);
        if is_system_metadata_name(file_name)
        {
            continue;
        }
        if let Some(pattern) = filter.pattern
            && !is_winner_pattern_match(pattern, &entry.target)
        {
            continue;
        }
        if let Some(from_mod) = filter.from_mod
            && !entry
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(from_mod))
        {
            continue;
        }
        // The settings counted are the deployed copy's.
        let Some(provider) = entry.deployed_winner() else {
            continue;
        };
        let Some(indexed) = by_id.get(&provider.to_ascii_lowercase()) else {
            continue;
        };
        let Some(source) = locate_source_for_target(indexed, &entry.target) else {
            continue;
        };
        // A legacy code-page config (ENB/ReShade presets are commonly cp1252)
        // still has settings to remix; decoding it must not drop it from the
        // list the way a UTF-8-only read did.
        let Ok((text, _encoding)) =
            read_text_any_encoding_capped(&source, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        // A `.dat` may be binary (fonts, archives); a NUL means it is not a
        // key/value config even if a stray `=` or tab decodes to one.
        if text.contains('\u{0}')
        {
            continue;
        }
        let settings = parse_preset(&text).len();
        if settings == 0
        {
            continue;
        }
        configs.push(ProfileConfig {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            settings,
        });
    }
    configs.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(configs);
}

/// Config extensions whose content can be key=value settings. Binary tables
/// (`.dat` token files, `.set` blobs) are not listed; a file that parses to no
/// settings is skipped, so the list is exactly what the preset tools can read.
pub(super) fn is_config_extension(target: &str) -> bool
{
    let extension = target
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    // extension-vocabulary: allow: generic configuration file formats recognized by the host
    return matches!(extension.as_deref(), Some("ini" | "cfg" | "conf"));
}
