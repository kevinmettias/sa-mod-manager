
/// Files two or more enabled mods share. Used by preflight so a run reports
/// what it will land before copying anything; identity (byte-identical copies)
/// is proven separately by `conflicts --diff`. A shared target a run never
/// copies (the game executable, a loader DLL, save data) is kept in the list
/// with its `protected` kind instead of being counted as a copied conflict.
pub(crate) fn collect_profile_conflicts(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<ProfileConflict>, AppError>
{
    return Ok(collect_profile_conflict_report(game_root, profile_name)?.conflicts);
}

/// Assets two or more of the profile's ModLoader folders provide, each with
/// the winner the profile's own run priorities pick. Every folder is its own
/// sandbox, so these never share a destination and the file conflicts miss
/// them, though ModLoader loads only one copy (or merges a data file).
pub(crate) fn collect_profile_modloader_conflicts(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<crate::planning::ModLoaderConflict>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let rows: Vec<&ContentEntry> = index
        .entries
        .iter()
        .filter(|entry| entry.category == ContentCategory::ModLoader)
        .collect();
    let priorities =
        super::modloader_priority::profile_modloader_priorities(game_root, profile_name).unwrap_or_default();
    let mut conflicts = crate::planning::modloader_conflicts(&rows, &priorities);
    // A file the profile hides from ModLoader loads from no mod folder: the
    // game keeps its own copy, so no folder wins it.
    let ignored = profile_ignore_entries(game_root, profile_name);
    conflicts.retain(|conflict| !crate::planning::should_skip_file(&ignored, Path::new(&conflict.asset)));
    return Ok(conflicts);
}

pub(crate) fn collect_profile_conflict_report(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileConflictReport, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let winners = profile_winner_map(game_root, profile_name)?;
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let mut conflicts = Vec::new();
    for entry in &index.entries
    {
        if entry.providers.len() < MIN_PROVIDERS_FOR_CONFLICT
        {
            continue;
        }
        let claims = winner_claims(&winners, &entry.target);
        let winner = pick_effective_winner(&entry.providers, &claims);
        conflicts.push(ProfileConflict {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            winner: winner.unwrap_or_default(),
            winner_override: claims.first().cloned(),
            protected: protected_target_kind(adapter, &entry.target),
            documentation: is_documentation_target(&entry.target),
            mergeable: adapter
                .is_some_and(|adapter| adapter.has_game_resource_file_merge(&entry.target)),
        });
    }
    conflicts.sort_by(|left, right| left.target.cmp(&right.target));
    let shadowed = shadowed_mods(&index.entries, &winners, adapter);
    return Ok(ProfileConflictReport {
        conflicts,
        shadowed,
    });
}

fn shadowed_mods(
    entries: &[ContentEntry],
    winners: &BTreeMap<String, String>,
    adapter: Option<GameAdapterId>,
) -> Vec<ShadowedMod>
{
    let mut provided: BTreeMap<String, usize> = BTreeMap::new();
    let mut won: BTreeMap<String, usize> = BTreeMap::new();
    let mut undecided: BTreeMap<String, usize> = BTreeMap::new();
    let mut winner_counts: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for entry in entries
    {
        if !is_copyable_target(adapter, &entry.target)
        {
            continue;
        }
        for provider in &entry.providers
        {
            *provided.entry(provider.clone()).or_default() += 1;
        }
        let claims = winner_claims(winners, &entry.target);
        match pick_effective_winner(&entry.providers, &claims)
        {
            Some(winner) =>
            {
                *won.entry(winner.clone()).or_default() += 1;
                for provider in &entry.providers
                {
                    *winner_counts
                        .entry(provider.clone())
                        .or_default()
                        .entry(winner.clone())
                        .or_default() += 1;
                }
            }
            None =>
            {
                for provider in &entry.providers
                {
                    *undecided.entry(provider.clone()).or_default() += 1;
                }
            }
        }
    }
    let mut shadowed = Vec::new();
    for (mod_id, count) in &provided
    {
        let has_win = won.get(mod_id).copied().unwrap_or(0) > 0;
        let has_undecided = undecided.get(mod_id).copied().unwrap_or(0) > 0;
        let contributes_something = *count > 0 && !has_win && !has_undecided;
        if !contributes_something
        {
            continue;
        }
        let Some((winner, won_by_winner)) = winner_counts.get(mod_id).and_then(|counts| {
            counts
                .iter()
                .max_by(|left, right| left.1.cmp(right.1).then_with(|| right.0.cmp(left.0)))
        }) else
        {
            continue;
        };
        shadowed.push(ShadowedMod {
            mod_id: mod_id.clone(),
            provided: *count,
            winner: winner.clone(),
            won_by_winner: *won_by_winner,
        });
    }
    shadowed.sort_by(|left, right| {
        right
            .provided
            .cmp(&left.provided)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return shadowed;
}

/// A mod is shadowed when it provides at least one copyable target and wins
/// none of them, with no undecided claim among them: something else lands
/// every file it offers. Sole-provider targets count as wins, so a mod with any
/// unshared content is not reported.
fn is_copyable_target(adapter: Option<GameAdapterId>, target: &str) -> bool
{
    let protected = protected_target_kind(adapter, target).is_some();
    return !protected && !is_documentation_target(target);
}

/// Classify a shared target an ordinary run never copies: the game executable
/// and loader proxies are runtime-layer files, and adapter save names are user
/// data. Everything else is ordinary copied content. Callers that already know
/// the adapter (the UI) pass it once rather than rediscovering per target.
pub(crate) fn protected_target_kind(
    adapter: Option<GameAdapterId>,
    target: &str,
) -> Option<String>
{
    if is_runtime_layer_file(Path::new(target))
    {
        return Some("runtime-layer".to_string());
    }
    let name = target.rsplit('/').next().unwrap_or(target);
    if adapter.is_some_and(|adapter| adapter.is_save_file_name(name))
    {
        return Some("save".to_string());
    }
    return None;
}

/// A shared target that carries documentation only: a readme, licence, system
/// metadata file or a documentation-format document. Generic `.txt` is not
/// enough on its own — GTA IV/V `commandline.txt` and engine data tables are
/// functional — so only documentation-looking names qualify.
pub(crate) fn is_documentation_target(target: &str) -> bool
{
    let name = target.rsplit('/').next().unwrap_or(target);
    if is_documentation_file_name(name)
    {
        return true;
    }
    let Some((_, extension)) = name.rsplit_once('.') else
    {
        return false;
    };
    return matches!(
        extension.to_ascii_lowercase().as_str(),
        "md" | "nfo" | "pdf" | "rtf" | "doc" | "docx" | "htm" | "html" | "url" | "lnk"
    );
}

/// Documentation-looking file names: readmes, licences and system metadata.
fn is_documentation_file_name(name: &str) -> bool
{
    return is_readme_name(name) || is_legal_document_name(name) || is_system_metadata_name(name);
}

/// Preflight warnings for shared files: what a run would overwrite, and what it
/// can never copy because it is runtime or save data the user installs by hand.
pub(crate) fn file_conflict_warnings(conflicts: &[ProfileConflict]) -> Vec<String>
{
    let mut warnings = Vec::new();
    let copied: Vec<&ProfileConflict> = conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_none() && !conflict.documentation)
        .collect();
    if !copied.is_empty()
    {
        let sample: Vec<String> = copied
            .iter()
            .take(CONFLICT_EVIDENCE_LIMIT)
            .map(|conflict| match conflict.winner.as_str() {
                "" => format!("{} (winner undecided)", conflict.target),
                winner => format!("{} (winner {winner})", conflict.target),
            })
            .collect();
        warnings.push(format!(
            "{} file(s) are shared by more than one mod; the later-loaded copy lands. `conflicts --diff` shows line differences and separates byte-identical copies, `explain <file>` shows winners, and `conflicts --by-mod` shows each mod's win/loss counts. Examples: {}",
            copied.len(),
            sample.join(", ")
        ));
    }
    let protected: Vec<&ProfileConflict> = conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_some())
        .collect();
    if !protected.is_empty()
    {
        let sample: Vec<&str> = protected
            .iter()
            .take(CONFLICT_EVIDENCE_LIMIT)
            .map(|conflict| conflict.target.as_str())
            .collect();
        warnings.push(format!(
            "{} shared target(s) are runtime or save files a run never copies; install one by hand if wanted. Examples: {}",
            protected.len(),
            sample.join(", ")
        ));
    }
    return warnings;
}

pub(crate) fn collect_mod_conflict_summary(
    game_root: &Path,
    profile_name: &str,
) -> Result<ModConflictReport, AppError>
{
    let report = collect_profile_conflict_report(game_root, profile_name)?;
    let steps = suggest_step_choices(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    return Ok(ModConflictReport {
        mods: summarize_conflicts(&report.conflicts),
        pairs: summarize_conflict_pairs(&report.conflicts),
        steps: summarize_step_suggestions(&steps),
        cross_kind,
        bootstrap,
        shadowed: report.shadowed,
    });
}

/// How many conflicting files one mod wins and loses: the per-mod view of the
/// same conflict list, for load-order decisions. A mod that only loses is the
/// candidate to move later; one that wins a large share is effectively last
/// for those files.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModConflictSummary
{
    pub(crate) mod_id: String,
    pub(crate) wins: usize,
    pub(crate) losses: usize,
    /// Shared files where no winner is decided (conflicting override claims).
    pub(crate) undecided: usize,
}

/// One winner/loser pair and how many shared files it decides: the smallest
/// actionable ordering unit ("moving B later than A flips these files").
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConflictPairSummary
{
    pub(crate) winner: String,
    pub(crate) loser: String,
    pub(crate) files: usize,
}

/// Which provider a load-order default would apply for each undecided shared
/// external-tool target, without repeating one row per game file.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SuggestedProvider
{
    pub(crate) mod_id: String,
    pub(crate) targets: usize,
}

/// The external-tool half of the conflict picture: copied-file conflicts do
/// not see packages that write the same game file inside an archive, so a
/// profile can report no file conflicts while a hundred targets are undecided.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepConflictSummary
{
    pub(crate) shared: usize,
    pub(crate) decided: usize,
    pub(crate) undecided: usize,
    pub(crate) suggested_providers: Vec<SuggestedProvider>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModConflictReport
{
    pub(crate) mods: Vec<ModConflictSummary>,
    pub(crate) pairs: Vec<ConflictPairSummary>,
    pub(crate) steps: StepConflictSummary,
    /// Files a copy and an external-tool step both claim.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) cross_kind: Vec<CrossKindCollision>,
    /// Runtime-layer files more than one enabled mod ships.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bootstrap: Vec<BootstrapCollision>,
    /// Enabled mods whose every copyable target is won by another mod.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) shadowed: Vec<ShadowedMod>,
}

/// Winner/loser pairs whose winner load order actually decides. Targets fixed
/// by a `winners` override are left out: moving the loser cannot flip them, so
/// they would make a pair's file count promise more than the action delivers.
fn summarize_conflict_pairs(conflicts: &[ProfileConflict]) -> Vec<ConflictPairSummary>
{
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for conflict in conflicts
    {
        // Load order cannot flip a file the run never copies or a documentation
        // file; a fixed override or an undecided target is not flipped either.
        if !is_orderable_conflict(conflict)
        {
            continue;
        }
        if conflict.winner.is_empty() || conflict.winner_override.is_some()
        {
            continue;
        }
        for provider in &conflict.providers
        {
            if *provider == conflict.winner
            {
                continue;
            }
            *counts
                .entry((conflict.winner.clone(), provider.clone()))
                .or_insert(0) += 1;
        }
    }
    let mut pairs: Vec<ConflictPairSummary> = counts
        .into_iter()
        .map(|((winner, loser), files)| ConflictPairSummary {
            winner,
            loser,
            files,
        })
        .collect();
    pairs.sort_by(|left, right| {
        right
            .files
            .cmp(&left.files)
            .then_with(|| left.winner.cmp(&right.winner))
            .then_with(|| left.loser.cmp(&right.loser))
    });
    return pairs;
}

/// Whether load order can meaningfully decide this conflict. Protected targets
/// are never copied and documentation has no functional effect, so neither is
/// an ordering choice.
fn is_orderable_conflict(conflict: &ProfileConflict) -> bool
{
    return conflict.protected.is_none() && !conflict.documentation;
}

fn summarize_step_suggestions(report: &StepSuggestionReport) -> StepConflictSummary
{
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for suggestion in &report.suggestions
    {
        *counts.entry(suggestion.suggested.clone()).or_insert(0) += 1;
    }
    let mut suggested_providers: Vec<SuggestedProvider> = counts
        .into_iter()
        .map(|(mod_id, targets)| SuggestedProvider { mod_id, targets })
        .collect();
    suggested_providers.sort_by(|left, right| {
        right
            .targets
            .cmp(&left.targets)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return StepConflictSummary {
        shared: report.shared,
        decided: report.shared.saturating_sub(report.undecided),
        undecided: report.undecided,
        suggested_providers,
    };
}

/// Move `loser` immediately after `winner` in the profile's load order, so the
/// loser's copies win the files the pair shares (profile `winners` overrides
/// still take precedence). The explicit human action behind a conflict pair;
/// every other mod keeps its relative position.
pub(crate) fn prefer_conflict_copy(
    game_root: &Path,
    profile_name: &str,
    winner: &str,
    loser: &str,
) -> Result<(), AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut ordered: Vec<(i32, String)> = profile
        .mods
        .iter()
        .map(|entry| (entry.load_order, entry.id.clone()))
        .collect();
    ordered.sort();
    let mut ids: Vec<String> = ordered.into_iter().map(|(_, id)| id).collect();
    // Ids as the user typed them (`ZZONE`) name the profile's own (`zzone`),
    // as every other command takes them; the move and the stored rule use
    // the profile's spelling, which a solve matches.
    let canonical = |typed: &str| ids.iter().find(|id| id.eq_ignore_ascii_case(typed)).cloned();
    let Some(loser) = canonical(loser) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{loser}`"
        )));
    };
    let Some(winner) = canonical(winner) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{winner}`"
        )));
    };
    if winner == loser
    {
        return Err(AppError::Usage(
            "a conflict pair needs two different mods".to_string(),
        ));
    }
    let Some(loser_index) = ids.iter().position(|id| *id == loser) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{loser}`"
        )));
    };
    let moved = ids.remove(loser_index);
    let Some(winner_index) = ids.iter().position(|id| *id == winner)
    else
    {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{winner}`"
        )));
    };
    ids.insert(winner_index + 1, moved);
    set_profile_mod_order_list(game_root, profile_name, &ids)?;
    // Record the choice as a profile rule so a later solve cannot split the
    // pair the user just decided.
    super::profile_rules::update_profile_order_rules(
        game_root,
        profile_name,
        RuleClear::Keep,
        &[(winner, loser)],
    )?;
    return Ok(());
}
