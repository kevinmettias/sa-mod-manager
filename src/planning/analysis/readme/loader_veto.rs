//! Readmes that rule out the adapter's loader layout, and the target strategy a vetoed package gets.
use crate::prelude::TargetStrategy;

use super::{PackageReport, BTreeSet, Component, GameAdapterId};

/// A package whose readme rules out the adapter's loader layout must not get a
/// loader root from the mirror heuristic. GTA SA readmes say "not compatible
/// with ModLoader installation" for packages meant to sit directly in the game
/// tree; without this the detector still routes `data/`/`models/` into
/// `modloader/<mod>` and delivers any root-level ASI a second time.
pub(in crate::planning::analysis) fn apply_readme_placement_vetoes(report: &mut PackageReport, context: &crate::game::GameContext)
{
    let adapter = context.adapter();
    if adapter.is_none() && context.readme_spec().is_none()
    {
        return;
    }
    let vetoed = report
        .readme_documents
        .iter()
        .any(|document| {
            context.readme_loader_ruled_out(adapter, &document.text.to_lowercase())
        });
    if !vetoed
    {
        return;
    }
    let mut kept = Vec::with_capacity(report.install_candidates.len());
    let mut absorbed_components = BTreeSet::new();
    let mut absorbed_notes = BTreeSet::new();
    let candidates = std::mem::take(&mut report.install_candidates);
    let has_whole_package_root = candidates
        .iter()
        .any(|candidate| candidate.source_root == ".");
    for mut candidate in candidates
    {
        if !candidate.target.mentions_modloader()
        {
            kept.push(candidate);
            continue;
        }
        candidate.target = TargetStrategy::ReadmeVeto;
        candidate.target_strategy = candidate.target.label().to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        if has_whole_package_root && candidate.source_root != "."
        {
            // The whole-package root mirrored into the game tree already
            // delivers this candidate's files; merge its evidence instead of
            // planning the same destination twice.
            absorbed_components.extend(candidate.component_paths);
            absorbed_notes.extend(candidate.notes);
            continue;
        }
        kept.push(candidate);
    }
    if let Some(root) = kept.iter_mut().find(|candidate| candidate.source_root == ".")
    {
        root.component_paths.extend(absorbed_components);
        root.notes.extend(absorbed_notes);
    }
    report.install_candidates = kept;
    report.context_hints.insert(
        "readme rules out the loader layout; the payload is planned directly in the game tree"
            .to_string(),
    );
}

/// Target strategy for a package whose readme vetoes the loader: not
/// `game root`, which maps to the bootstrap kind and never runs.
pub(in crate::planning::analysis) const README_VETO_TARGET_STRATEGY: &str = "game directory (loader layout vetoed)";

/// Whether a lowercased readme rules out the adapter's loader layout: it says
/// so outright, or names an install without the loader and the loader nowhere
/// else. Beside another mention of the loader, "without `ModLoader`" names the
/// second of two methods the readme offers.
pub(in crate::planning::analysis) fn is_loader_ruled_out(lower: &str, adapter: GameAdapterId) -> bool
{
    if adapter.placement_veto_phrases().iter().any(|phrase| lower.contains(phrase))
    {
        return true;
    }
    let loader_free = adapter.loader_free_phrases();
    if !loader_free.iter().any(|phrase| lower.contains(phrase))
    {
        return false;
    }
    let mut rest = lower.to_string();
    for phrase in loader_free
    {
        rest = rest.replace(phrase, " ");
    }
    return !adapter.loader_readme_names().iter().any(|name| rest.contains(name));
}
