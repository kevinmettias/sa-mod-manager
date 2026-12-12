/// Composed profile entries carry ModLoader priority 100 per slot.
#[cfg(test)]
const BASE_LOAD_ORDER: i32 = 100;
/// Fixture values: the composed profile under judgment is what this names.
#[cfg(test)]
const SAMPLE_COUNT: usize = 2;
use crate::planning::{
    ContentIndex, IndexedMod, build_content_index, effective_install_roots,
    locate_source_for_target, parse_preset, is_winner_pattern_match,
};
use crate::prelude::{
    AppError, GameAdapterId, MAX_CONTROL_FILE_BYTES, discover_install_at, is_system_metadata_name,
    read_capped, read_mod_config_json, read_profile_json, read_text_any_encoding_capped,
    state_directory, write_text_atomic,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// One file selection for a composition: a target pattern and, optionally, the
/// mod whose copy to take (`None` takes the profile's winner).
#[derive(Clone, Debug)]
pub(crate) struct ComposePick
{
    /// A target pattern, or empty when `family` selects the pick.
    pub(crate) pattern: String,
    /// An adapter asset family (`texture`, `model`); the adapter decides which
    /// extensions belong to it.
    pub(crate) family: Option<String>,
    pub(crate) from: Option<String>,
    /// Targets this pick must leave out (normal maps, readmes, …), matched by
    /// the same pattern rules as `pattern`.
    pub(crate) skip: Vec<String>,
}

/// One pick as stored in a compose plan document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ComposePlanPick
{
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) take: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skip: Vec<String>,
}

/// A saved selection: replayable and shareable, so a curated texture pack is a
/// document rather than a series of ad-hoc commands.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ComposePlanFile
{
    #[serde(default = "compose_plan_version")]
    pub(crate) version: u32,
    pub(crate) picks: Vec<ComposePlanPick>,
}

const COMPOSE_PLAN_VERSION: u32 = 1;

fn compose_plan_version() -> u32
{
    return COMPOSE_PLAN_VERSION;
}

/// Read a compose plan document into picks.
pub(crate) fn read_compose_plan(path: &Path) -> Result<Vec<ComposePick>, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let plan: ComposePlanFile = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid compose plan {}: {err}", path.display()))
    })?;
    if plan.version > COMPOSE_PLAN_VERSION
    {
        return Err(AppError::Usage(format!(
            "compose plan {} is version {}, newer than this manager supports (max {COMPOSE_PLAN_VERSION})",
            path.display(),
            plan.version
        )));
    }
    let mut picks = Vec::new();
    for (index, pick) in plan.picks.into_iter().enumerate()
    {
        let plan_pick_to_compose_value = plan_pick_to_compose(index, pick);
        picks.push(plan_pick_to_compose_value?);
    }
    return Ok(picks);
}

fn plan_pick_to_compose(index: usize, pick: ComposePlanPick) -> Result<ComposePick, AppError>
{
    return match (pick.take, pick.family)
    {
        (Some(pattern), None) => Ok(ComposePick {
            pattern,
            family: None,
            from: pick.from,
            skip: pick.skip,
        }),
        (None, Some(family)) => Ok(ComposePick {
            pattern: String::new(),
            family: Some(family),
            from: pick.from,
            skip: pick.skip,
        }),
        _ => Err(AppError::Usage(format!(
            "compose plan pick {} must have exactly one of `take` or `family`",
            index + 1
        ))),
    };
}

/// One shell-ready `compose` command taking the given targets from one mod in
/// the named profile: each target becomes a `--take` with shell quoting, so the
/// text the UI copies is exactly what the CLI parses back.
pub(crate) fn compose_command_line(
    targets: &[String],
    from_mod: &str,
    profile: &str,
    skips: &[String],
) -> String
{
    let mut parts = vec!["compose <output-dir>".to_string()];
    for target in targets
    {
        parts.push(format!("--take {}", quote_argument(target)));
    }
    parts.push(format!("--from {}", quote_argument(from_mod)));
    parts.push(format!("--profile {}", quote_argument(profile)));
    for skip in skips
    {
        parts.push(format!("--skip {}", quote_argument(skip)));
    }
    return parts.join(" ");
}

/// Quote one argument for a shell command line when it needs it; real mod
/// folders contain spaces, and a copied command must survive paste unchanged.
fn quote_argument(argument: &str) -> String
{
    let needs_quotes = argument
        .chars()
        .any(|character| character.is_whitespace() || character == '"');
    if !needs_quotes
    {
        return argument.to_string();
    }
    let escaped = argument.replace('"', "\\\"");
    return format!("\"{escaped}\"");
}

/// The plan document for a set of picks (what `--save-plan` writes).
pub(crate) fn compose_plan_document(picks: &[ComposePick]) -> serde_json::Value
{
    let entries: Vec<serde_json::Value> = picks
        .iter()
        .map(|pick| {
            let mut object = serde_json::Map::new();
            match &pick.family
            {
                Some(family) =>
                {
                    object.insert(
                        "family".to_string(),
                        serde_json::Value::String(family.clone()),
                    );
                }
                None =>
                {
                    object.insert(
                        "take".to_string(),
                        serde_json::Value::String(pick.pattern.clone()),
                    );
                }
            }
            if let Some(from) = &pick.from
            {
                object.insert("from".to_string(), serde_json::Value::String(from.clone()));
            }
            if !pick.skip.is_empty()
            {
                object.insert("skip".to_string(), serde_json::json!(pick.skip));
            }
            return serde_json::Value::Object(object);
        })
        .collect();
    let mut document = serde_json::Map::new();
    document.insert(
        "version".to_string(),
        serde_json::Value::from(COMPOSE_PLAN_VERSION),
    );
    document.insert("picks".to_string(), serde_json::Value::Array(entries));
    return serde_json::Value::Object(document);
}

#[derive(Clone, Debug)]
pub(crate) struct ComposeOptions
{
    pub(crate) profile: String,
    pub(crate) output: PathBuf,
    pub(crate) picks: Vec<ComposePick>,
    /// Skip patterns applied to every pick (each pick may also carry its own).
    pub(crate) skips: Vec<String>,
    pub(crate) dry_run: bool,
}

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
fn is_config_extension(target: &str) -> bool
{
    let extension = target
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    return matches!(extension.as_deref(), Some("ini" | "cfg" | "conf"));
}

/// One picked file, with its provenance: which mod it came from and where that
/// mod's copy lives.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ComposedFile
{
    pub(crate) target: String,
    pub(crate) mod_id: String,
    pub(crate) source: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ComposeReport
{
    pub(crate) profile: String,
    pub(crate) output: String,
    /// Machine-readable provenance, written beside the output folder so an
    /// imported composition never carries a stray payload file.
    pub(crate) manifest: String,
    pub(crate) files: Vec<ComposedFile>,
    /// Pick patterns that matched no content, or a `--from` mod that provides
    /// none of the matched targets.
    pub(crate) unmatched: Vec<String>,
    pub(crate) dry_run: bool,
}
