use crate::planning::{
    IndexedMod, build_content_index, effective_install_roots, locate_source_for_target,
    winner_pattern_matches,
};
use crate::prelude::{
    AppError, GameAdapterId, discover_install_at, read_mod_config_json, read_profile_json,
    state_directory, write_text_atomic,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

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
}

#[derive(Clone, Debug)]
pub(crate) struct ComposeOptions
{
    pub(crate) profile: String,
    pub(crate) output: PathBuf,
    pub(crate) picks: Vec<ComposePick>,
    pub(crate) dry_run: bool,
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
    let state = state_directory(game_root);
    if options.output == game_root || options.output.starts_with(&state)
    {
        return Err(AppError::Usage(format!(
            "compose output {} must be outside the game root and manager state",
            options.output.display()
        )));
    }
    let indexed = profile_mods(game_root, &options.profile)?;
    let index = build_content_index(&indexed);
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
                .filter(|entry| winner_pattern_matches(&pick.pattern, &entry.target))
                .collect(),
        };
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
                None => entry.providers.last().cloned(),
            };
            let Some(provider) = provider else {
                let wanted = pick.from.as_deref().unwrap_or("the profile");
                unmatched.push(format!("{} (from {wanted})", entry.target));
                continue;
            };
            let Some(indexed_mod) = by_id.get(&provider.to_ascii_lowercase()) else {
                unmatched.push(format!("{} (from {provider})", entry.target));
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

/// The asset family of a target path, as the adapter defines it.
fn target_family(adapter: GameAdapterId, target: &str) -> Option<&'static str>
{
    let extension = target.rsplit('.').next().unwrap_or("");
    return adapter.asset_family(extension);
}

/// A compose target as a relative path under the output package; absolute
/// paths and `..` segments are refused so a target can never escape it.
fn relative_target_path(target: &str) -> Result<PathBuf, AppError>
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

/// The profile's enabled mods with their roots, in load order.
fn profile_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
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
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}
