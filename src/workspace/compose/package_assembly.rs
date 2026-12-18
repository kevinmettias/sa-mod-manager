//! Assembling the composed package: matching each pick against the profile's content, copying the chosen mod's copy of every matched target into the output tree, and writing the manifest and README.

use super::output_containment::ensure_separate_compose_output;
use super::provenance::{provenance_readme, sibling_manifest_path};
use super::asset_listing::target_family;
use crate::planning::{
    IndexedMod,
    locate_source_for_target, is_winner_pattern_match,
};
use crate::prelude::{
    AppError, write_text_atomic,
};
use crate::game::GameContext;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use super::{ComposeOptions, ComposeReport, profile_mods, profile_content_index, ComposedFile, relative_target_path};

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
    let context = GameContext::resolve(game_root);
    let adapter = context.adapter();
    let mut files: Vec<ComposedFile> = Vec::new();
    let mut unmatched = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for pick in &options.picks
    {
        let matched: Vec<_> = match &pick.family
        {
            Some(family) =>
            {
                if adapter.is_none() && context.compatibility().is_none()
                {
                    return Err(AppError::Usage(
                        "compose --take-family needs a detected game install (no adapter found)"
                            .to_string(),
                    ));
                }
                index
                    .entries
                    .iter()
                    .filter(|entry| {
                        target_family(&context, adapter, &entry.target) == Some(family.as_str())
                    })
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
