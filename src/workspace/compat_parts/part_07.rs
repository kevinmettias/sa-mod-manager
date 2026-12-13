
#[cfg(test)]
mod tests
{
    use super::*;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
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
    fn is_inclusive(self) -> bool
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
    let priorities = super::modloader_priority::profile_modloader_priorities(game_root, profile_name);
    let winners = profile_winner_map(game_root, profile_name)?;
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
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
            protected: protected_target_kind(adapter, &entry.target),
            documentation: is_documentation_target(&entry.target),
            mergeable: adapter
                .is_some_and(|adapter| adapter.has_game_resource_file_merge(&entry.target)),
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
fn is_target_query_match(target: &str, normalized: &str) -> bool
{
    let target = target.to_ascii_lowercase();
    let basename = target.rsplit('/').next().unwrap_or(&target);
    return target == normalized || target.ends_with(normalized) || basename == normalized;
}

fn provider_differences(
    mods: &[IndexedMod],
    target: &str,
    providers: &[String],
    winner_id: &str,
) -> Vec<ProviderDifference>
{
    let Some(winner_mod) = mods.iter().find(|indexed| indexed.id == winner_id) else {
        return Vec::new();
    };
    let winner_source = locate_source_for_target(winner_mod, target);
    let winner_text = conflict_text(target, winner_source.as_deref());
    let mut differences = vec![ProviderDifference {
        mod_id: winner_id.to_string(),
        role: "winner".to_string(),
        source: winner_source
            .as_deref()
            .map(|path| path.display().to_string()),
        comparison: if winner_source.is_some() { "reference" } else { "missing" }.to_string(),
        winner_lines: Vec::new(),
        loser_lines: Vec::new(),
    }];
    for provider in providers.iter().filter(|id| id.as_str() != winner_id)
    {
        let Some(indexed) = mods.iter().find(|mod_config| &mod_config.id == provider) else {
            continue;
        };
        let source = locate_source_for_target(indexed, target);
        let text = conflict_text(target, source.as_deref());
        let comparison = provider_comparison(&ProviderComparison {
            target,
            winner_source: winner_source.as_deref(),
            winner_text: winner_text.as_deref(),
            source: source.as_deref(),
            text: text.as_deref(),
        });
        let (winner_lines, loser_lines) = match (&winner_text, &text, comparison)
        {
            (Some(winner), Some(loser), "text") if winner != loser =>
            {
                if is_config_conflict_target(target)
                {
                    (
                        config_lines_unique_to(winner, loser),
                        config_lines_unique_to(loser, winner),
                    )
                }
                else
                {
                    (lines_unique_to(winner, loser), lines_unique_to(loser, winner))
                }
            }
            _ => (Vec::new(), Vec::new()),
        };
        differences.push(ProviderDifference {
            mod_id: provider.clone(),
            role: "loser".to_string(),
            source: source.as_deref().map(|path| path.display().to_string()),
            comparison: comparison.to_string(),
            winner_lines,
            loser_lines,
        });
    }
    return differences;
}

/// Largest pair of binary files the conflict review will read to prove them
/// identical. Above this, reading gigabytes of game archive on every review
/// would cost more than the answer is worth, so the target stays reported as
/// `binary` — identity is only ever claimed when proven.
const BINARY_COMPARE_LIMIT_BYTES: u64 = 32 * 1024 * 1024;

/// The inputs that decide how one provider's copy compares to the winner's.
/// Bundled so the classification reads as one question and keeps the parameter
/// count honest.
struct ProviderComparison<'a>
{
    target: &'a str,
    winner_source: Option<&'a Path>,
    winner_text: Option<&'a str>,
    source: Option<&'a Path>,
    text: Option<&'a str>,
}

fn conflict_text(target: &str, source: Option<&Path>) -> Option<String>
{
    let path = source?;
    if !is_text_conflict_target(target)
    {
        return None;
    }
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > MAX_CONFLICT_TEXT_BYTES
    {
        return None;
    }
    return Some(read_text_keeping_lines(path));
}

fn provider_comparison(context: &ProviderComparison<'_>) -> &'static str
{
    let Some(source) = context.source else {
        return "missing";
    };
    if let Some(loser) = context.text
    {
        let same_as_winner = context
            .winner_text
            .map(|winner| winner == loser)
            .unwrap_or(false);
        return if same_as_winner { "identical" } else { "text" };
    }
    if is_text_conflict_target(context.target)
    {
        return "too-large";
    }
    let proven = context
        .winner_source
        .and_then(|winner| files_are_identical(winner, source));
    return match proven
    {
        Some(true) => "identical",
        _ => "binary",
    };
}

/// Whether two files hold the same bytes: `None` when the comparison was not
/// attempted (unreadable, or larger than the review limit).
fn files_are_identical(left: &Path, right: &Path) -> Option<bool>
{
    let left_metadata = fs::metadata(left).ok()?;
    let right_metadata = fs::metadata(right).ok()?;
    if left_metadata.len() != right_metadata.len()
    {
        return Some(false);
    }
    if left_metadata.len() > BINARY_COMPARE_LIMIT_BYTES
    {
        return None;
    }
    let left_bytes = fs::read(left).ok()?;
    let right_bytes = fs::read(right).ok()?;
    return Some(left_bytes == right_bytes);
}

/// External-tool targets whose label matches an explain query, so a conflict
/// reported as `archive::destination` can be explained too.
fn external_step_matches(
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

/// The line-level evidence for one mod in one conflict: the matching target's
/// `loser` differences. Shared by the UI's inline preview and "Keep mine" so
/// both show and apply exactly the same values.
pub(crate) fn losing_differences_for_mod(
    explanation: &Explanation,
    mod_id: &str,
    target: &str,
) -> Vec<ProviderDifference>
{
    let Some(matched) = explanation
        .matches
        .iter()
        .find(|matched| matched.target.eq_ignore_ascii_case(target))
    else {
        return Vec::new();
    };
    return matched
        .differences
        .iter()
        .filter(|difference| difference.role == "loser" && difference.mod_id == mod_id)
        .cloned()
        .collect();
}

/// A portable patch document that keeps a losing provider's values: every key
/// the winner overrides on the losing side becomes a `set-key` operation with
/// that provider's value, applied after all copies. The output is the same
/// format `profile-import-patches` reads, so a conflict can become a patch in
/// one step without hand-writing offsets.
pub(crate) fn patch_template_for_target(
    target: &str,
    differences: &[ProviderDifference],
) -> serde_json::Value
{
    let mut operations: Vec<serde_json::Value> = Vec::new();
    let mut seen: BTreeSet<(Option<String>, String, String)> = BTreeSet::new();
    for difference in differences.iter().filter(|item| item.role == "loser")
    {
        for pair in pair_lines_by_key(&difference.winner_lines, &difference.loser_lines)
        {
            let (Some(_winner), Some(loser)) = (&pair.winner, &pair.loser) else {
                continue;
            };
            let Some((key, value)) = key_value_of_line(&loser.text) else {
                continue;
            };
            if !seen.insert((loser.section.clone(), key.clone(), value.clone()))
            {
                continue;
            }
            let mut operation = serde_json::json!({
                "op": "set-key",
                "key": key,
                "value": value,
            });
            if let Some(section) = &loser.section
            {
                operation["section"] = serde_json::Value::String(section.clone());
            }
            operations.push(operation);
        }
    }
    return serde_json::json!({
        "version": 1,
        "patches": { target: operations },
    });
}

/// A one-setting patch document for a key/value line the user chose to keep
/// from a losing provider — the same `set-key` shape `profile-import-patches`
/// reads, so the Conflicts tab's per-line action and the bulk template agree.
pub(crate) fn single_value_patch_document(
    target: &str,
    key: &str,
    value: &str,
    section: Option<&str>,
) -> serde_json::Value
{
    let mut operation = serde_json::json!({ "op": "set-key", "key": key, "value": value });
    if let Some(section) = section
    {
        operation["section"] = serde_json::Value::String(section.to_string());
    }
    let mut targets = serde_json::Map::new();
    targets.insert(
        target.to_string(),
        serde_json::json!([operation]),
    );
    let mut document = serde_json::Map::new();
    document.insert("version".to_string(), serde_json::json!(1));
    document.insert("patches".to_string(), serde_json::Value::Object(targets));
    return serde_json::Value::Object(document);
}

pub(crate) fn is_config_conflict_target(target: &str) -> bool
{
    let extension = target
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    return matches!(
        extension.as_deref(),
        Some("ini" | "cfg" | "dat" | "ide" | "ipl" | "set")
    );
}

fn is_text_conflict_target(target: &str) -> bool
{
    let extension = target.rsplit_once('.').map(|(_, extension)| extension);
    let Some(extension) = extension else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();
    return CONFLICT_TEXT_EXTENSIONS
        .iter()
        .any(|known| *known == extension);
}
