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

/// Build a package folder from files picked out of a profile's content: for
/// each target pattern, copy one mod's copy of every matching target into the
/// output tree at its game-relative path, and record where each byte came from.
/// This is the file-level composition step for remixing textures or any other
/// asset family; it never edits the source mods and the output is an ordinary
/// package the manager can import or wrap.
pub(crate) fn compose_package(
    game_root: &Path,
    options: &ComposeOptions,
) -> Result<ComposeReport, AppError>
{
    if options.picks.is_empty()
    {
        return Err(AppError::Usage(
            "compose needs at least one --take <target pattern>".to_string(),
        ));
    }
    let indexed = profile_mods(game_root, &options.profile)?;
    ensure_separate_compose_output(game_root, &options.output, &indexed)?;
    let index = profile_content_index(game_root, &options.profile, &indexed)?;
    let by_id: BTreeMap<String, &IndexedMod> = indexed
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let mut files: Vec<ComposedFile> = Vec::new();
    let mut unmatched = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for pick in &options.picks
    {
        let matched: Vec<_> = match &pick.family
        {
            Some(family) =>
            {
                let Some(adapter) = adapter else {
                    return Err(AppError::Usage(
                        "compose --take-family needs a detected game install (no adapter found)"
                            .to_string(),
                    ));
                };
                index
                    .entries
                    .iter()
                    .filter(|entry| target_family(adapter, &entry.target) == Some(family.as_str()))
                    .collect()
            }
            None => index
                .entries
                .iter()
                .filter(|entry| is_winner_pattern_match(&pick.pattern, &entry.target))
                .collect(),
        };
        let skip_patterns: Vec<&String> = pick.skip.iter().chain(options.skips.iter()).collect();
        let matched: Vec<_> = matched
            .into_iter()
            .filter(|entry| {
                !skip_patterns
                    .iter()
                    .any(|pattern| is_winner_pattern_match(pattern, &entry.target))
            })
            .collect();
        if matched.is_empty()
        {
            let label = pick
                .family
                .as_ref()
                .map(|family| format!("family:{family}"))
                .unwrap_or_else(|| pick.pattern.clone());
            unmatched.push(label);
            continue;
        }
        for entry in matched
        {
            let provider = match &pick.from
            {
                Some(wanted) => entry
                    .providers
                    .iter()
                    .find(|provider| provider.eq_ignore_ascii_case(wanted))
                    .cloned(),
                // The file the profile deploys, winner rules applied.
                None => entry.deployed_winner().map(str::to_string),
            };
            let Some(provider) = provider else {
                let reason = match pick.from.as_deref()
                {
                    Some(wanted) => format!("not provided by {wanted}"),
                    None => "winner rules disagree, so the profile deploys no copy".to_string(),
                };
                unmatched.push(format!("{} ({reason})", entry.target));
                continue;
            };
            let Some(indexed_mod) = by_id.get(&provider.to_ascii_lowercase()) else {
                unmatched.push(format!("{} (provider {provider} is not indexed)", entry.target));
                continue;
            };
            let Some(source) = locate_source_for_target(indexed_mod, &entry.target) else {
                unmatched.push(format!("{} (source missing in {provider})", entry.target));
                continue;
            };
            if !written.insert(entry.target.to_ascii_lowercase())
            {
                // An earlier pick already took this target; first pick wins.
                continue;
            }
            files.push(ComposedFile {
                target: entry.target.clone(),
                mod_id: provider,
                source: source.display().to_string(),
            });
            if options.dry_run
            {
                continue;
            }
            let destination = options.output.join(relative_target_path(&entry.target)?);
            if let Some(parent) = destination.parent()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&source, &destination)?;
        }
    }
    let manifest = sibling_manifest_path(&options.output);
    let report = ComposeReport {
        profile: options.profile.clone(),
        output: options.output.display().to_string(),
        manifest: manifest.display().to_string(),
        files,
        unmatched,
        dry_run: options.dry_run,
    };
    if !options.dry_run
    {
        fs::create_dir_all(&options.output)?;
        let manifest_text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize compose manifest: {err}")))?;
        write_text_atomic(&manifest, &format!("{manifest_text}\n"))?;
        // A README is documentation, so importing the composed folder ignores
        // it; the machine-readable manifest lives beside the folder instead.
        write_text_atomic(
            &options.output.join("README.txt"),
            &provenance_readme(&report),
        )?;
    }
    return Ok(report);
}

/// Refuse an output folder whose game-relative copies would land on the
/// game's own files (the output is the game root), in the manager's state, or
/// inside a source mod the composition reads, which compose never edits.
/// Paths are compared as the file system resolves them, so another spelling
/// of the same folder (`game/data/..`, another case on Windows, a link) is
/// the same folder. A folder of its own inside the game folder is allowed.
fn ensure_separate_compose_output(
    game_root: &Path,
    output: &Path,
    mods: &[IndexedMod],
) -> Result<(), AppError>
{
    let resolved = resolved_location(output);
    let refusal = |what: String| {
        return Err(AppError::Usage(format!(
            "compose output {} is {what}; choose a folder outside it",
            output.display()
        )));
    };
    if resolved == resolved_location(game_root)
    {
        return refusal("the game root itself".to_string());
    }
    if resolved.starts_with(resolved_location(&state_directory(game_root)))
    {
        return refusal("inside the manager state".to_string());
    }
    for indexed_mod in mods
    {
        if resolved.starts_with(resolved_location(&indexed_mod.source_root))
        {
            return refusal(format!("inside the source of mod {}", indexed_mod.id));
        }
    }
    return Ok(());
}

/// Where a path leads once the file system resolves it: absolute, the part
/// that exists in its stored spelling (links followed, case as on disk), and
/// the part still to be created appended with `.` and `..` applied.
fn resolved_location(path: &Path) -> PathBuf
{
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let components: Vec<Component<'_>> = absolute.components().collect();
    for existing in (1..=components.len()).rev()
    {
        let Ok(mut resolved) = components[..existing].iter().collect::<PathBuf>().canonicalize() else {
            continue;
        };
        for component in &components[existing..]
        {
            match component
            {
                Component::ParentDir =>
                {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
        }
        return resolved;
    }
    return absolute;
}

/// The asset family of a target path, as the adapter defines it.
fn target_family(adapter: GameAdapterId, target: &str) -> Option<&'static str>
{
    let extension = target.rsplit('.').next().unwrap_or("");
    return adapter.asset_family(extension);
}

/// `<output>.compose.json`, beside the package folder.
fn sibling_manifest_path(output: &Path) -> PathBuf
{
    let name = output
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "compose".to_string());
    return output.with_file_name(format!("{name}.compose.json"));
}

/// Human-readable provenance written into the composed package.
fn provenance_readme(report: &ComposeReport) -> String
{
    let mut text = String::new();
    text.push_str("Composition provenance\n======================\n\n");
    text.push_str(&format!("profile: {}\n", report.profile));
    text.push_str(&format!("files: {}\n\n", report.files.len()));
    for file in &report.files
    {
        text.push_str(&format!("{} <- {}\n", file.target, file.mod_id));
    }
    if !report.unmatched.is_empty()
    {
        text.push_str("\nunmatched\n---------\n");
        for unmatched in &report.unmatched
        {
            text.push_str(&format!("{unmatched}\n"));
        }
    }
    text.push_str(&format!("\nmanifest: {}\n", report.manifest));
    return text;
}

/// A compose target as a relative path under the output package; absolute
/// paths and `..` segments are refused so a target can never escape it.
pub(crate) fn relative_target_path(target: &str) -> Result<PathBuf, AppError>
{
    let mut path = PathBuf::new();
    for part in target.replace('\\', "/").split('/')
    {
        if part.is_empty() || part == "."
        {
            continue;
        }
        if part == ".."
        {
            return Err(AppError::Usage(format!(
                "compose target `{target}` escapes the package root"
            )));
        }
        path.push(part);
    }
    if path.as_os_str().is_empty()
    {
        return Err(AppError::Usage(format!(
            "compose target `{target}` names no file"
        )));
    }
    return Ok(path);
}

/// The content index of a profile's mods (from [`profile_mods`]) with the
/// profile's `winners` rules applied, so each entry's winner is the provider a
/// run deploys.
pub(crate) fn profile_content_index(
    game_root: &Path,
    profile_name: &str,
    mods: &[IndexedMod],
) -> Result<ContentIndex, AppError>
{
    let mut index = build_content_index(mods);
    let profile_winner_map_value = super::compat::profile_winner_map(game_root, profile_name);
    index.apply_winner_rules(&profile_winner_map_value?);
    return Ok(index);
}

/// The profile's enabled mods with their roots, in load order.
pub(crate) fn profile_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let skip_files = crate::planning::profile_skip_files(&profile);
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips copies nothing: it provides no config.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            continue;
        }
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            skip_files: skip_files.clone(),
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    #[test]
    fn compose_never_writes_into_the_game_folder()
    {
        use crate::prelude::unix_now;

        // The output was refused only when its path equalled the game root's
        // spelling exactly. The root written another way (`game/sub/..`, or
        // in another case on Windows) passed and the picked files were
        // copied over the game's own with no journal; the manager state in
        // another case passed too, and so did a folder inside a source mod,
        // which compose promises never to edit.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let root = std::env::temp_dir().join(format!("sa-mod-manager-compose-inside-{stamp}"));
        let source = std::env::temp_dir().join(format!("sa-mod-manager-compose-inside-src-{stamp}"));
        let state = state_directory(&root);
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("a.ini"), "Owner=mod\n").fixture("write fixture");
        let config = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{"id": "m", "enabled": true, "load_order": BASE_LOAD_ORDER, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let compose = |output: PathBuf| {
            return compose_package(
                &root,
                &ComposeOptions {
                    profile: "p".to_string(),
                    output,
                    picks: vec![ComposePick {
                        pattern: "data/a.ini".to_string(),
                        family: None,
                        from: None,
                        skip: Vec::new(),
                    }],
                    skips: Vec::new(),
                    dry_run: true,
                },
            );
        };
        for output in refused_compose_outputs(&root, &source)
        {
            let error = compose(output.clone()).expect_err("an output that overlaps the game, state or a source is refused");
            assert!(error.to_string().contains("choose a folder"), "{}: {error}", output.display());
        }
        // A folder of its own inside the game folder stays a valid output.
        let report = compose(root.join("remix")).fixture("compose into a new game subfolder");
        assert_eq!(report.files.len(), 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
        fs::remove_dir_all(&source).fixture("remove fixture");
    }

/// The output folders the fixture tries to compose into: game, state and a
/// source mod, including the differently spelled and differently cased forms.
fn refused_compose_outputs(root: &Path, source: &Path) -> Vec<PathBuf>
{
    let mut refused = vec![root.join("data").join(".."), source.join("remix")];
    if cfg!(windows)
    {
        refused.push(PathBuf::from(root.display().to_string().to_uppercase()));
        refused.push(root.join(".SA-MOD-MANAGER").join("remix"));
    }
    return refused;
}

    #[test]
    fn compose_takes_the_file_the_winner_rule_deploys()
    {
        use crate::prelude::unix_now;

        // Without --from, compose took the last provider in load order, so
        // under a winner rule it packaged a file the profile never deploys.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compose-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, id) in ["early", "late"].into_iter().enumerate()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("a.ini"), format!("Owner={id}\n"))
                .fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": "x",
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": BASE_LOAD_ORDER * (index as i32 + 1),
                "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": entries,
                "winners": {"data/a.ini": "early"}
            })
            .to_string(),
        )
        .fixture("write fixture");

        let report = compose_package(
            &root,
            &ComposeOptions {
                profile: "p".to_string(),
                output: std::env::temp_dir().join("sa-mod-manager-compose-winner-unused"),
                picks: vec![ComposePick {
                    pattern: "data/a.ini".to_string(),
                    family: None,
                    from: None,
                    skip: Vec::new(),
                }],
                skips: Vec::new(),
                dry_run: true,
            },
        )
        .fixture("compose");

        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].mod_id, "early");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_the_run_skips_provides_no_config()
    {
        use crate::prelude::unix_now;
        use std::env;

        // A mod still awaiting review (or disabled in its own mod.json) copies
        // nothing, but the config list counted it as a provider, and as the
        // winner whose settings were read, when it came last.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compose-deploys-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, (id, review)) in [("early", "auto"), ("late", "needs-review")].into_iter().enumerate()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("a.ini"), format!("Owner={id}\n"))
                .fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": "x",
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "review": review,
                    "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": BASE_LOAD_ORDER * (index as i32 + 1),
                "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({"version": 1, "name": "p", "mods": entries}).to_string(),
        )
        .fixture("write fixture");

        let configs = list_profile_configs(
            &root,
            "p",
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        .fixture("configs");

        assert_eq!(configs.len(), 1);
        assert_eq!(configs[0].providers, vec!["early".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_plan_round_trips_through_its_document()
    {
        let picks = vec![
            ComposePick {
                pattern: "models/txd/*.txd".to_string(),
                family: None,
                from: Some("alpha".to_string()),
                skip: vec!["*_n.txd".to_string()],
            },
            ComposePick {
                pattern: String::new(),
                family: Some("texture".to_string()),
                from: None,
                skip: Vec::new(),
            },
        ];
        let document = compose_plan_document(&picks);
        let plan: ComposePlanFile = serde_json::from_value(document).fixture("plan parses");
        assert_eq!(plan.version, COMPOSE_PLAN_VERSION);
        let mut round_tripped = Vec::new();
        for (index, pick) in plan.picks.into_iter().enumerate()
        {
            round_tripped.push(plan_pick_to_compose(index, pick).fixture("valid pick"));
        }
        assert_eq!(round_tripped.len(), SAMPLE_COUNT);
        assert_eq!(round_tripped[0].pattern, "models/txd/*.txd");
        assert_eq!(round_tripped[0].from.as_deref(), Some("alpha"));
        assert_eq!(round_tripped[0].skip, vec!["*_n.txd".to_string()]);
        assert_eq!(round_tripped[1].family.as_deref(), Some("texture"));
    }

    #[test]
    fn a_compose_command_line_quotes_paths_with_spaces()
    {
        let targets = vec![
            "models/txd/skin.txd".to_string(),
            "Optional Traffic Edits/popcycle.dat".to_string(),
        ];
        let command = compose_command_line(&targets, "alpha", "stress", &[]);
        assert_eq!(
            command,
            "compose <output-dir> --take models/txd/skin.txd --take \"Optional Traffic Edits/popcycle.dat\" --from alpha --profile stress"
        );
        let command = compose_command_line(&targets, "alpha", "stress", &["*_n.txd".to_string()]);
        assert!(command.ends_with("--skip *_n.txd"), "{command}");
    }

    #[test]
    fn a_plan_pick_needs_exactly_one_selector()
    {
        let neither = plan_pick_to_compose(
            0,
            ComposePlanPick {
                take: None,
                family: None,
                from: None,
                skip: Vec::new(),
            },
        );
        assert!(matches!(
            neither,
            Err(AppError::Usage(ref message)) if message.contains("exactly one")
        ));
        let both = plan_pick_to_compose(
            0,
            ComposePlanPick {
                take: Some("a".to_string()),
                family: Some("texture".to_string()),
                from: None,
                skip: Vec::new(),
            },
        );
        assert!(matches!(
            both,
            Err(AppError::Usage(ref message)) if message.contains("exactly one")
        ));
    }
}

/// One content target available to compose from, with its providers.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileAsset
{
    pub(crate) target: String,
    /// In load order; the last provider is the winner.
    pub(crate) providers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) family: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AssetFilter<'a>
{
    /// Adapter asset family (`texture`, `model`).
    pub(crate) family: Option<&'a str>,
    /// Target name pattern.
    pub(crate) pattern: Option<&'a str>,
    /// Only targets this mod provides.
    pub(crate) from_mod: Option<&'a str>,
}

/// List the profile's content targets (what a run would write), optionally
/// filtered by an adapter asset family, a name pattern and a providing mod —
/// the inventory a user picks assets from before composing.
pub(crate) fn list_profile_assets(
    game_root: &Path,
    profile: &str,
    filter: AssetFilter<'_>,
) -> Result<Vec<ProfileAsset>, AppError>
{
    let family = filter.family;
    let pattern = filter.pattern;
    let from_mod = filter.from_mod;
    let mods = profile_mods(game_root, profile)?;
    let index = build_content_index(&mods);
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    if family.is_some() && adapter.is_none()
    {
        return Err(AppError::Usage(
            "asset families need a detected game install (no adapter found)".to_string(),
        ));
    }
    let mut assets = Vec::new();
    for entry in &index.entries
    {
        let entry_family = adapter
            .and_then(|adapter| target_family(adapter, &entry.target))
            .map(str::to_string);
        if let Some(wanted) = family
            && entry_family.as_deref() != Some(wanted)
        {
            continue;
        }
        if let Some(pattern) = pattern
            && !is_winner_pattern_match(pattern, &entry.target)
        {
            continue;
        }
        if let Some(from_mod) = from_mod
            && !entry
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(from_mod))
        {
            continue;
        }
        assets.push(ProfileAsset {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            family: entry_family,
        });
    }
    assets.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(assets);
}
