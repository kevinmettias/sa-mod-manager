//! Explains one queried target: its providers, the winner, and the external steps, collisions and `ModLoader` state behind it.

use super::{Serialize, ProviderDifference, is_false_flag, ManualStepTarget, CrossKindCollision, BootstrapCollision, Path, AppError, indexed_mods, build_content_index, profile_winner_map, winner_claims, pick_effective_winner, provider_differences, protected_target_kind_for_context, is_documentation_target, collect_cross_kind_collisions, collect_bootstrap_collisions, BTreeSet, collect_profile_modloader_conflicts, profile_ignore_entries, collect_manual_step_inventory};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProviderInfo
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) modloader_folder: Option<String>,
    pub(crate) modloader_priority: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExplainedTarget
{
    pub(crate) target: String,
    pub(crate) category: String,
    pub(crate) providers: Vec<ProviderInfo>,
    pub(crate) winner: String,
    /// The profile `winners` override that decided this target, when one applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) winner_override: Option<String>,
    /// `runtime-layer` or `save` when an ordinary run never copies this target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) protected: Option<String>,
    /// Documentation-only target (readme, licence, changelog).
    #[serde(skip_serializing_if = "is_false_flag")]
    pub(crate) documentation: bool,
    pub(crate) mergeable: bool,
    /// Populated by `explain --diff` for conflicting targets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) differences: Vec<ProviderDifference>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Explanation
{
    pub(crate) query: String,
    pub(crate) profile: String,
    pub(crate) matches: Vec<ExplainedTarget>,
    /// External-tool targets (OpenIV writes inside archives) whose label
    /// matches the query; these are not content-index targets, so they are
    /// reported separately rather than forced into a provider winner model.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) external_matches: Vec<ManualStepTarget>,
    /// Files the query names that an enabled mod copies and another mod's
    /// external-tool step also writes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) cross_kind: Vec<CrossKindCollision>,
    /// Runtime/bootstrap files the query names that more than one mod ships.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bootstrap_matches: Vec<BootstrapCollision>,
    /// The folder ModLoader loads each matched asset from. Copies in separate
    /// mod folders never share a destination, so each of `matches` wins only
    /// its own sandbox path, not the game.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) modloader_conflicts: Vec<crate::planning::ModLoaderConflict>,
    /// Matched assets the profile hides from ModLoader (`IgnoreFiles`): no mod
    /// folder's copy loads, the game keeps its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) modloader_ignored: Vec<String>,
}

/// Whether an explanation includes the per-provider difference detail.
#[derive(Clone, Copy)]
pub(crate) enum DifferenceDetail
{
    Include,
    Omit,
}

impl DifferenceDetail
{
    pub(super) fn is_inclusive(self) -> bool
    {
        return matches!(self, DifferenceDetail::Include);
    }
}

/// Explain every content target that matches `query`, in load order, including
/// the ModLoader priority for sandboxed folders.
///
/// `include_differences` adds per-provider source paths and, for text files,
/// the settings lines the winner overrides or introduces. Computing it reads
/// provider files, so ordinary `explain` skips it.
pub(crate) fn explain_target_with_diff(
    game_root: &Path,
    profile_name: &str,
    query: &str,
    differences: DifferenceDetail,
) -> Result<Explanation, AppError>
{
    let include_differences = differences.is_inclusive();
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let priorities = super::super::modloader_priority::profile_modloader_priorities(game_root, profile_name);
    let winners = profile_winner_map(game_root, profile_name)?;
    let context = crate::game::GameContext::resolve(game_root);
    let adapter = context.adapter();
    // Spelled as a game file: `./x` and `.\x` (typed in a shell at the game
    // folder) name `x`.
    let normalized = crate::reporting::normalize_game_file_path(query.trim()).to_ascii_lowercase();
    let mut matches = Vec::new();
    for entry in &index.entries
    {
        if !is_target_query_match(&entry.target, &normalized)
        {
            continue;
        }
        let providers = entry
            .providers
            .iter()
            .map(|provider| {
                let load_order = mods
                    .iter()
                    .position(|indexed| &indexed.id == provider)
                    .map(|position| position as i32)
                    .unwrap_or(-1);
                let folder = modloader_folder_for_target(&entry.target);
                let priority = folder
                    .as_deref()
                    .and_then(|folder| priorities.as_ref().map(|section| section.for_folder(folder)));
                return ProviderInfo {
                    mod_id: provider.clone(),
                    load_order,
                    modloader_folder: folder,
                    modloader_priority: priority,
                };
            })
            .collect();
        let claims = winner_claims(&winners, &entry.target);
        let winner = pick_effective_winner(&entry.providers, &claims);
        let winner_id = winner.unwrap_or_default();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        let differences = if include_differences && entry.providers.len() > 1 && !winner_id.is_empty()
        {
            provider_differences(&mods, &entry.target, &entry.providers, &winner_id)
        }
        else
        {
            Vec::new()
        };
        matches.push(ExplainedTarget {
            target: entry.target.clone(),
            category: format!("{:?}", entry.category),
            providers,
            winner: winner_id,
            winner_override: claims.first().cloned(),
            protected: protected_target_kind_for_context(Some(&context), adapter, &entry.target),
            documentation: is_documentation_target(&entry.target),
            mergeable: context.has_game_resource_file_merge(adapter, &entry.target),
            differences,
        });
    }
    matches.sort_by(|left, right| left.target.cmp(&right.target));
    // Both halves are shown even when a copied target matched: a step writing
    // the same file is exactly the case the user needs to see.
    let external_matches = external_step_matches(game_root, profile_name, &normalized)?;
    let cross_kind: Vec<CrossKindCollision> = collect_cross_kind_collisions(game_root, profile_name)?
        .into_iter()
        .filter(|collision| is_target_query_match(&collision.target, &normalized))
        .collect();
    let bootstrap_matches: Vec<BootstrapCollision> =
        collect_bootstrap_collisions(game_root, profile_name)?
            .into_iter()
            .filter(|collision| is_target_query_match(&collision.target, &normalized))
            .collect();
    let assets: BTreeSet<String> = matches
        .iter()
        .filter_map(|target| crate::planning::modloader_virtual_asset(&target.target))
        .collect();
    let modloader_conflicts = collect_profile_modloader_conflicts(game_root, profile_name)?
        .into_iter()
        .filter(|conflict| assets.contains(&conflict.asset))
        .collect();
    let ignored = profile_ignore_entries(game_root, profile_name);
    let modloader_ignored = assets
        .into_iter()
        .filter(|asset| crate::planning::should_skip_file(&ignored, Path::new(asset)))
        .collect();
    return Ok(Explanation {
        query: query.to_string(),
        profile: profile_name.to_string(),
        matches,
        external_matches,
        cross_kind,
        bootstrap_matches,
        modloader_conflicts,
        modloader_ignored,
    });
}

/// Whether an explain query names this target by full path, suffix or basename.
pub(super) fn is_target_query_match(target: &str, normalized: &str) -> bool
{
    let target = target.to_ascii_lowercase();
    let basename = target.rsplit('/').next().unwrap_or(&target);
    return target == normalized || target.ends_with(normalized) || basename == normalized;
}

/// External-tool targets whose label matches an explain query, so a conflict
/// reported as `archive::destination` can be explained too.
pub(super) fn external_step_matches(
    game_root: &Path,
    profile_name: &str,
    normalized: &str,
) -> Result<Vec<ManualStepTarget>, AppError>
{
    if normalized.is_empty()
    {
        return Ok(Vec::new());
    }
    let report = collect_manual_step_inventory(game_root, profile_name)?;
    let matches: Vec<ManualStepTarget> = report
        .targets
        .into_iter()
        .filter(|target| {
            let label = target.target.to_ascii_lowercase();
            let destination = label.rsplit("::").next().unwrap_or(&label);
            let basename = destination.rsplit('/').next().unwrap_or(destination);
            label == normalized
                || label.ends_with(normalized)
                || destination == normalized
                || basename == normalized
        })
        .collect();
    return Ok(matches);
}

pub(super) fn modloader_folder_for_target(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    if !segments.next()?.eq_ignore_ascii_case("modloader")
    {
        return None;
    }
    let folder = segments.next()?;
    if folder.is_empty() || folder.starts_with('.')
    {
        return None;
    }
    return Some(folder.to_string());
}
