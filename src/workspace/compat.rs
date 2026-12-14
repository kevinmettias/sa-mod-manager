// folder-organization: coherent: the eleven ordinal files are include! fragments of one module, each covering one compat question; the include order is the reading order, and the sections subfolder holds the longer checks that outgrew a single part
use crate::prelude::*;

/// A file is only a conflict when at least two providers claim it.
const MIN_PROVIDERS_FOR_CONFLICT: usize = 2;
/// How many differing files a finding lists before truncating evidence.
const CONFLICT_EVIDENCE_LIMIT: usize = 5;
/// How many archives a layer-order finding samples.
const ARCHIVE_SAMPLE_LIMIT: usize = 3;
/// ModLoader's highest priority number.
const MAX_MODLOADER_PRIORITY: i32 = 100;

/// Fixture values shared by the test modules: the profile data under judgment
/// is what these name.
#[cfg(test)]
const SAMPLE_FILE_COUNT: usize = 2;
#[cfg(test)]
const SAMPLE_PAIR_COUNT: usize = 3;
#[cfg(test)]
const SAMPLE_SHARED: usize = 4;
#[cfg(test)]
const SAMPLE_UNDECIDED: usize = 3;
#[cfg(test)]
const SAMPLE_SECOND_LOAD_ORDER: i32 = 90;
#[cfg(test)]
const SAMPLE_FIRST_LOAD_ORDER: i32 = 10;
#[cfg(test)]
const SAMPLE_NEXT_LOAD_ORDER: i32 = 20;
#[cfg(test)]
const SAMPLE_FIRST_MATCHING_LINE: usize = 2;
#[cfg(test)]
const SAMPLE_NEXT_MATCHING_LINE: usize = 3;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFix
{
    pub(crate) kind: String,
    pub(crate) file: Option<String>,
    pub(crate) above: Option<String>,
    pub(crate) below: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFinding
{
    pub(crate) rule: String,
    pub(crate) kind: String,
    pub(crate) severity: String,
    pub(crate) message: String,
    pub(crate) evidence: Vec<String>,
    pub(crate) fix: Option<CompatFix>,
}

/// Text-file detail is bounded so `explain --diff` cannot stall on a huge log
/// or asset that happens to share a text extension.
const MAX_CONFLICT_TEXT_BYTES: u64 = 2 * 1024 * 1024;
const CONFLICT_TEXT_EXTENSIONS: [&str; 15] = [
    "ini", "cfg", "txt", "xml", "json", "yml", "yaml", "dat", "ide", "ipl", "csv", "lua", "js",
    "set", "md",
];

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProviderInfo
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) modloader_folder: Option<String>,
    pub(crate) modloader_priority: Option<i32>,
}

/// One provider's file behind a conflicting target, and — for text files —
/// the settings lines the winner has that this provider lacks and the lines
/// this provider would have contributed that the winner overrides. This is
/// generic package/file detail: it applies to any adapter's content roots.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProviderDifference
{
    pub(crate) mod_id: String,
    /// "winner" for the surviving file, "loser" for a copy it replaces.
    pub(crate) role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<String>,
    /// `reference`, `identical`, `text`, `binary`, `missing` or `too-large`.
    pub(crate) comparison: String,
    /// Lines the winner sets that this provider does not.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) winner_lines: Vec<LineAt>,
    /// Lines this provider sets that the winner overrides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) loser_lines: Vec<LineAt>,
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

/// Semantic checks driven by the bundled/user compatibility catalog.
/// A rule's `when` tokens all have to match enabled ids; `unless` tokens must not.
pub(crate) fn check_profile_compat(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<CompatFinding>, AppError>
{
    return check_profile_compat_with(game_root, profile_name, super::rules::compat_rules());
}

fn check_profile_compat_with(
    game_root: &Path,
    profile_name: &str,
    rules: Vec<super::rules::CompatRule>,
) -> Result<Vec<CompatFinding>, AppError>
{
    let install = discover_install_at(game_root);
    let ids = profile_ids(game_root, profile_name)?;
    let mut findings = Vec::new();
    for rule in rules
    {
        if !crate::game::is_compat_rule_applicable(install.as_ref(), rule.adapter.as_deref())
            || !is_rule_match(&rule, &ids)
        {
            continue;
        }
        match rule.kind.as_str()
        {
            "conflict" => {
                let rule_evidence_value_2 = rule_evidence(&rule, &ids);
                let rule_finding_value_5 = rule_finding(&rule, rule_evidence_value_2);
                findings.push(rule_finding_value_5);
            }
            "warning" => {
                let rule_evidence_value = rule_evidence(&rule, &ids);
                let rule_finding_value_4 = rule_finding(&rule, rule_evidence_value);
                findings.push(rule_finding_value_4);
            }
            "ignore_file" =>
            {
                if let Some(finding) =
                    ignore_file_finding(game_root, profile_name, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            "requires" =>
            {
                if let Some(finding) = requires_finding(game_root, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            "priority_above" => {
                if let Some(evidence) = priority_order_evidence(&rule, game_root, profile_name)
                {
                    let rule_finding_value = rule_finding(&rule, evidence);
                    findings.push(rule_finding_value);
                }
            }
            _ => {}
        }
    }
    return Ok(findings);
}

/// The finding an `ignore_file` rule raises when a matched mod ships the file
/// and the profile does not ignore it.
fn ignore_file_finding(
    game_root: &Path,
    profile_name: &str,
    rule: &super::rules::CompatRule,
    ids: &BTreeSet<String>,
) -> Option<CompatFinding>
{
    let file = rule.file.as_deref()?;
    let targets: Vec<String> = ids
        .iter()
        .filter(|id| rule.target.iter().any(|token| is_id_match(id, token)))
        .cloned()
        .collect();
    let present = targets
        .iter()
        .any(|id| has_library_file(game_root, id, file));
    if !present || has_profile_file_ignore(game_root, profile_name, file)
    {
        return None;
    }
    let mut evidence = rule_evidence(rule, ids);
    evidence.push(format!("{} is not in IgnoreFiles for this profile", file));
    return Some(rule_finding(rule, evidence));
}

/// The finding a `requires` rule raises when neither a mod nor an installed
/// dependency satisfies it.
fn requires_finding(
    game_root: &Path,
    rule: &super::rules::CompatRule,
    ids: &BTreeSet<String>,
) -> Option<CompatFinding>
{
    let required = rule.requires.as_deref()?;
    let satisfied_by_mod = ids.iter().any(|id| is_id_match(id, required));
    // `=` marks the id as exact; the catalog's ids carry no marker, so it is
    // stripped before the lookup, as preflight does.
    let dependency_id = required.trim().trim_start_matches('=').trim();
    let satisfied_by_dependency =
        super::dependencies::collect_dependency_status(game_root)
            .into_iter()
            .any(|status| status.id.eq_ignore_ascii_case(dependency_id) && status.found);
    if satisfied_by_mod || satisfied_by_dependency
    {
        return None;
    }
    let mut evidence = rule.evidence.clone();
    evidence.push(format!("missing dependency: {required}"));
    return Some(rule_finding(rule, evidence));
}

/// Apply every rule fix that can be expressed safely in the profile: currently
/// `ignore_file` entries land in the profile's `ignore_files` list, which is
/// rendered into ModLoader's `IgnoreFiles` on the next run.
pub(crate) fn apply_compat_fixes(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let findings = check_profile_compat(game_root, profile_name)?;
    let mut fixed = Vec::new();
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut changed = false;
    let mut profile = read_profile_json(&path)?;
    for finding in &findings
    {
        let Some(fix) = &finding.fix else {
            continue;
        };
        if fix.kind == "priority_above"
        {
            let (Some(above), Some(below)) = (fix.above.as_deref(), fix.below.as_deref()) else {
                continue;
            };
            // The rule finds its folders by a fragment of their name. Pinned
            // under the fragment, which names no folder, the fix never applied.
            let Some(priorities) = super::modloader_priority::profile_modloader_priorities(game_root, profile_name)
            else
            {
                continue;
            };
            let state = state_directory(game_root);
            let mut overrides = read_modloader_overrides(&state, profile_name);
            for (folder, _) in folders_named_by(&priorities, above)
            {
                super::modloader_priority::set_folder_priority(&mut overrides, &folder, Some(MAX_MODLOADER_PRIORITY));
            }
            for (folder, _) in folders_named_by(&priorities, below)
            {
                super::modloader_priority::set_folder_priority(&mut overrides, &folder, Some(1));
            }
            write_modloader_overrides(&state, profile_name, &overrides)?;
            fixed.push(format!(
                "priority {above} above {below} ({})",
                finding.rule
            ));
            changed = true;
            continue;
        }
        if fix.kind != "ignore_file"
        {
            continue;
        }
        let Some(file) = &fix.file else {
            continue;
        };
        let entry = profile
            .extra
            .entry("ignore_files".to_string())
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        let Some(items) = entry.as_array_mut() else {
            continue;
        };
        let present = items
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|value| value.eq_ignore_ascii_case(file));
        if !present
        {
            items.push(serde_json::Value::String(file.clone()));
            fixed.push(format!("ignore {file} ({})", finding.rule));
            changed = true;
        }
    }
    if changed
    {
        write_profile_json_file(&path, game_root, &profile)?;
        record_fix(game_root, profile_name, &fixed)?;
    }
    return Ok(fixed);
}

fn record_fix(game_root: &Path, profile_name: &str, fixed: &[String]) -> Result<(), AppError>
{
    let provenance = state_directory(game_root).join("provenance");
    fs::create_dir_all(&provenance)?;
    let record = serde_json::json!({
        "version": 1,
        "profile": profile_name,
        "fixes": fixed,
        "applied_unix": unix_now(),
    });
    let line = serde_json::to_string(&record)
        .map_err(|err| AppError::Tool(format!("serialize compat fix: {err}")))?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(provenance.join("fixes.jsonl"))?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    return Ok(());
}

/// One target claimed by more than one enabled mod, with the winner.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileConflict
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod that materializes the file, after `winners` overrides. Empty when
    /// a winner override suppresses every copy.
    pub(crate) winner: String,
    /// The profile `winners` override that decided this target, when one applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) winner_override: Option<String>,
    /// A shared file an ordinary run never copies (`runtime-layer` executable or
    /// loader, `save` data). The choice belongs to the user, outside the
    /// manager, so this is not an overwrite any run performs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) protected: Option<String>,
    /// Documentation-only target (readme, licence, changelog): a run copies one
    /// copy, but nothing functional is overridden and load order cannot matter.
    #[serde(skip_serializing_if = "is_false_flag")]
    pub(crate) documentation: bool,
    pub(crate) mergeable: bool,
}

fn is_false_flag(value: &bool) -> bool
{
    return !*value;
}

/// Group conflicted content targets by the adapter's declared asset family.
/// This is the asset layer of the conflict hierarchy: two mods replacing the
/// same texture are still one file conflict, but the grouping answers "how many
/// texture/model assets are contested" without game-specific branches here.
pub(crate) fn group_conflicts_by_asset_family(
    adapter: Option<GameAdapterId>,
    conflicts: &[ProfileConflict],
) -> BTreeMap<String, Vec<String>>
{
    let Some(adapter) = adapter else
    {
        return BTreeMap::new();
    };
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for conflict in conflicts
    {
        let extension = conflict
            .target
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or_default();
        if let Some(family) = adapter.asset_family(extension)
        {
            groups
                .entry(family.to_string())
                .or_default()
                .push(conflict.target.clone());
        }
    }
    return groups;
}

/// Read a profile's `winners` map (pattern → mod id); empty when absent.
pub(crate) fn profile_winner_map(
    game_root: &Path,
    profile_name: &str,
) -> Result<BTreeMap<String, String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    return Ok(crate::planning::profile_winners(&profile));
}

/// The claims that decide a target, as the run applies them: only a claim
/// whose named mod provides the target counts. A claim by a mod that lacks it
/// decides nothing (the run never suppresses a copy for it).
fn effective_claims<'a>(providers: &[String], claims: &'a [String]) -> Vec<&'a String>
{
    return claims
        .iter()
        .filter(|claim| providers.iter().any(|provider| provider.eq_ignore_ascii_case(claim)))
        .collect();
}

/// The mod that actually materializes a target once `winners` claims are
/// applied, exactly as a run applies them (see `effective_winner`, which the
/// content index uses too).
pub(crate) fn pick_effective_winner(providers: &[String], claims: &[String]) -> Option<String>
{
    return crate::planning::effective_winner(providers, claims).cloned();
}

/// One enabled mod whose copyable files all lose to another mod: it currently
/// installs no game file through a run. A duplicate or older import left
/// enabled beside its successor is the common cause; the remedy is to disable
/// one or move it, not to change what a run copies.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ShadowedMod
{
    pub(crate) mod_id: String,
    /// Copyable targets it provides (protected and documentation excluded).
    pub(crate) provided: usize,
    /// The mod that wins the most of them.
    pub(crate) winner: String,
    pub(crate) won_by_winner: usize,
}

/// The whole profile conflict picture from one content scan: the shared targets
/// and the mods that contribute nothing because every target they provide is
/// won elsewhere.
#[derive(Clone, Debug)]
pub(crate) struct ProfileConflictReport
{
    pub(crate) conflicts: Vec<ProfileConflict>,
    pub(crate) shadowed: Vec<ShadowedMod>,
}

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

fn summarize_conflicts(conflicts: &[ProfileConflict]) -> Vec<ModConflictSummary>
{
    let mut counts: BTreeMap<String, ModConflictSummary> = BTreeMap::new();
    for conflict in conflicts
    {
        // A run never copies a protected target and documentation has no
        // functional effect, so no load-order move can win or lose either;
        // counting them would recommend an ordering that does nothing.
        if !is_orderable_conflict(conflict)
        {
            continue;
        }
        for provider in &conflict.providers
        {
            let entry = counts
                .entry(provider.clone())
                .or_insert_with(|| ModConflictSummary {
                    mod_id: provider.clone(),
                    wins: 0,
                    losses: 0,
                    undecided: 0,
                });
            if conflict.winner.is_empty()
            {
                entry.undecided += 1;
            }
            else if conflict.winner == *provider
            {
                entry.wins += 1;
            }
            else
            {
                entry.losses += 1;
            }
        }
    }
    let mut summary: Vec<ModConflictSummary> = counts.into_values().collect();
    summary.sort_by(|left, right| {
        right
            .losses
            .cmp(&left.losses)
            .then_with(|| right.wins.cmp(&left.wins))
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return summary;
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TextConflictDifference
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    pub(crate) winner: String,
    pub(crate) differences: Vec<ProviderDifference>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConflictDifferenceReport
{
    pub(crate) profile: String,
    /// Every file conflict in the profile, before the display cap.
    pub(crate) conflicts: usize,
    /// Text/config conflicts that resolved a winner and can be compared.
    pub(crate) with_differences: usize,
    /// Conflicts whose every provider ships the same bytes (text or binary,
    /// binary only when the files are small enough to prove), so load order
    /// decides which copy lands but nothing is actually overridden.
    pub(crate) identical: usize,
    /// Shared targets a run never copies (the game executable, a loader DLL,
    /// save data), so there is no copy to compare.
    pub(crate) protected: usize,
    /// Shared documentation targets (readmes, licences): copied, but with no
    /// functional effect to compare.
    pub(crate) documentation: usize,
    /// Conflicts with no line-level evidence and no identity proof: binary
    /// content or unreadable copies. Together with `with_differences`,
    /// `identical`, `protected`, `documentation` and `undecided` this accounts
    /// for every conflict.
    pub(crate) without_line_review: usize,
    /// Conflicts whose winner patterns disagree: no mod would copy the file,
    /// so there is no winner to compare. Preflight blocks a run in this state.
    pub(crate) undecided: Vec<UndecidedConflict>,
    /// Entries left out by `limit`.
    pub(crate) truncated: usize,
    pub(crate) entries: Vec<TextConflictDifference>,
}

/// A conflict that cannot be compared because the profile's winner overrides
/// name different mods for the same target.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct UndecidedConflict
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod ids the matching winner patterns claim, in profile order.
    pub(crate) claims: Vec<String>,
}

/// Line-level evidence behind every text/config conflict in one pass: the same
/// per-provider comparison `explain --diff` prints for one target, run over
/// the whole profile so a 160-file conflict list can be reviewed without 160
/// commands. Binary targets are still compared (so an all-identical binary
/// group counts toward `identical`) but carry no lines, so they are left out
/// of `entries`.
pub(crate) fn collect_conflict_differences(
    game_root: &Path,
    profile_name: &str,
    limit: usize,
) -> Result<ConflictDifferenceReport, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let winners = profile_winner_map(game_root, profile_name)?;
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let mut entries = Vec::new();
    let mut undecided = Vec::new();
    let mut conflicts = 0;
    let mut identical = 0;
    let mut protected = 0;
    let mut documentation = 0;
    let mut without_line_review = 0;
    for entry in &index.entries
    {
        if entry.providers.len() < MIN_PROVIDERS_FOR_CONFLICT
        {
            continue;
        }
        conflicts += 1;
        if protected_target_kind(adapter, &entry.target).is_some()
        {
            protected += 1;
            continue;
        }
        if is_documentation_target(&entry.target)
        {
            documentation += 1;
            continue;
        }
        let claims = winner_claims(&winners, &entry.target);
        let winner_id = pick_effective_winner(&entry.providers, &claims).unwrap_or_default();
        if winner_id.is_empty()
        {
            undecided.push(UndecidedConflict {
                target: entry.target.clone(),
                providers: entry.providers.clone(),
                claims,
            });
            continue;
        }
        let differences = provider_differences(&mods, &entry.target, &entry.providers, &winner_id);
        if is_all_copies_identical(&differences)
        {
            identical += 1;
            continue;
        }
        let has_line_evidence = differences
            .iter()
            .any(|difference| difference.comparison == "text");
        if !has_line_evidence
        {
            without_line_review += 1;
            continue;
        }
        entries.push(TextConflictDifference {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            winner: winner_id,
            differences,
        });
    }
    entries.sort_by(|left, right| left.target.cmp(&right.target));
    undecided.sort_by(|left, right| left.target.cmp(&right.target));
    let with_differences = entries.len();
    let truncated = entries.len().saturating_sub(limit);
    entries.truncate(limit);
    return Ok(ConflictDifferenceReport {
        profile: profile_name.to_string(),
        conflicts,
        with_differences,
        identical,
        protected,
        documentation,
        without_line_review,
        undecided,
        truncated,
        entries,
    });
}

/// Whether every losing provider's file is byte-identical to the winner's.
/// Such a target is still a conflict for materialization (one copy lands), but
/// there is no content to review or patch, so it is counted separately instead
/// of being listed as a line-level difference.
fn is_all_copies_identical(differences: &[ProviderDifference]) -> bool
{
    let mut losers = differences
        .iter()
        .filter(|difference| difference.role == "loser")
        .peekable();
    if losers.peek().is_none()
    {
        return false;
    }
    return losers.all(|difference| difference.comparison == "identical");
}

/// Two enabled mods whose external-tool steps name the same package-relative
/// path are alternatives in practice: applying both writes the same
/// destination twice, and the manager cannot materialize either step, so it
/// must at least report the choice.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepCollision
{
    pub(crate) path: String,
    pub(crate) providers: Vec<String>,
}

/// One runtime-layer file two enabled mods both ship (an ASI loader, proxy DLL
/// or ModLoader runtime). Runs never copy bootstrap roots, so load order cannot
/// pick between them; the user installs one provider's layer by hand.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapCollision
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The provider the user installed, when one is recorded (`step-choice`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

/// The evidence for a `priority_above` rule violated by the current priorities.
fn priority_order_evidence(
    rule: &super::rules::CompatRule,
    game_root: &Path,
    profile_name: &str,
) -> Option<Vec<String>>
{
    let above = rule.above.as_deref()?;
    let below = rule.below.as_deref()?;
    let priorities = super::modloader_priority::profile_modloader_priorities(game_root, profile_name)?;
    let above_priority = folders_named_by(&priorities, above).first().map(|(_, value)| *value);
    let below_priority = folders_named_by(&priorities, below).first().map(|(_, value)| *value);
    let (Some(above_priority), Some(below_priority)) = (above_priority, below_priority)
    else
    {
        return None;
    };
    if above_priority > below_priority
    {
        return None;
    }
    let mut evidence = rule.evidence.clone();
    evidence.push(format!("{above}={above_priority}, {below}={below_priority}"));
    return Some(evidence);
}

/// The ModLoader folders, with their priorities, that a `priority_above` rule
/// names by `fragment`: every folder whose name contains it.
fn folders_named_by(priorities: &crate::planning::ModLoaderPriorities, fragment: &str) -> Vec<(String, i32)>
{
    let fragment = fragment.to_lowercase();
    return priorities
        .by_folder
        .iter()
        .filter(|(folder, _)| folder.to_lowercase().contains(&fragment))
        .map(|(folder, value)| (folder.clone(), *value))
        .collect();
}

fn oiv_payload_targets(package: &Path) -> OivPayloadTargets
{
    let Ok(summary) = inspect_oiv_package(package) else {
        return OivPayloadTargets::Unreadable;
    };
    return OivPayloadTargets::Found(
        summary
            .targets
            .iter()
            .map(|target| oiv_target_label(&target.archive, &target.destination))
            .collect(),
    );
}

/// What an OpenIV payload yields for the step-target report.
enum OivPayloadTargets
{
    Found(Vec<String>),
    Unreadable,
}

/// Every bootstrap file provided by more than one enabled mod, keyed
/// case-insensitively because Windows resolves both spellings to one file.
pub(crate) fn collect_bootstrap_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<BootstrapCollision>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let mut per_mod: Vec<(String, Vec<String>)> = Vec::new();
    for indexed in &mods
    {
        per_mod.push((indexed.id.clone(), indexed_bootstrap_targets(indexed)));
    }
    let mut collisions = bootstrap_collisions_from(&per_mod);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    if let Ok(profile) = read_profile_json(&profile_path)
    {
        apply_bootstrap_choices(&mut collisions, &step_choices_from_profile(&profile));
    }
    return Ok(collisions);
}

/// The bootstrap file targets one indexed mod provides.
fn indexed_bootstrap_targets(indexed: &crate::planning::IndexedMod) -> Vec<String>
{
    let mut targets = Vec::new();
    for root in &indexed.roots
    {
        if !root.kind.eq_ignore_ascii_case("bootstrap")
        {
            continue;
        }
        let Ok(relative) = path_from_package_root(&root.source) else {
            continue;
        };
        let source = indexed.source_root.join(&relative);
        let Ok(files) = collect_files_recursive(&source) else {
            continue;
        };
        for file in files
        {
            let Ok(relative_file) = file.strip_prefix(&source) else {
                continue;
            };
            let name = if relative_file.as_os_str().is_empty()
            {
                file.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_string()
            }
            else
            {
                relative_file.to_string_lossy().replace('\\', "/")
            };
            let bootstrap_target_path_value = bootstrap_target_path(&root.target, &name);
            targets.push(bootstrap_target_path_value);
        }
    }
    return targets;
}

fn bootstrap_target_path(target_root: &str, relative: &str) -> String
{
    let base = normalize_path(target_root);
    if base.is_empty() || base == "."
    {
        return relative.to_string();
    }
    return format!("{}/{relative}", base.trim_end_matches('/'));
}

fn bootstrap_collisions_from(per_mod: &[(String, Vec<String>)]) -> Vec<BootstrapCollision>
{
    let mut owners: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for (id, targets) in per_mod
    {
        for target in targets
        {
            let identity = target.to_ascii_lowercase();
            let entry = owners
                .entry(identity)
                .or_insert_with(|| (target.clone(), Vec::new()));
            if !entry.1.iter().any(|provider| provider == id)
            {
                entry.1.push(id.clone());
            }
        }
    }
    let mut collisions: Vec<BootstrapCollision> = owners
        .into_values()
        .filter(|(_, providers)| providers.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(target, providers)| BootstrapCollision {
            target,
            providers,
            chosen: None,
        })
        .collect();
    collisions.sort_by(|left, right| left.target.cmp(&right.target));
    return collisions;
}

pub(crate) fn collect_manual_step_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<ManualStepCollision>, AppError>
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
    let mut owned: BTreeMap<String, Vec<ManualPayload>> = BTreeMap::new();
    for entry in &profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        owned.insert(config.id.clone(), config.manual_payloads.clone());
    }
    let mods: Vec<(String, &[ManualPayload])> = owned
        .iter()
        .map(|(id, payloads)| (id.clone(), payloads.as_slice()))
        .collect();
    return Ok(manual_step_collisions_from(&mods));
}

fn manual_step_collisions_from(mods: &[(String, &[ManualPayload])]) -> Vec<ManualStepCollision>
{
    let mut owners: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for (id, payloads) in mods
    {
        for payload in *payloads
        {
            // Save data goes to the user's save folder; two mods shipping a
            // save are alternatives, but they are not applied anywhere. An
            // uninstaller is a removal step, and unrelated mods often name
            // theirs `Uninstaller.oiv`; a shared name is not a shared target.
            // The path test also covers payloads imported before the tool was
            // classified as `uninstall`.
            let removal_step =
                payload.tool == "uninstall" || is_uninstall_path(&payload.path);
            // An OpenIV package is named by its author (often `Install.oiv`);
            // where it writes is in its assembly, and those targets are
            // compared on their own, so a shared package name is no collision.
            let is_openiv_package = payload.path.to_ascii_lowercase().ends_with(".oiv");
            // condition-shape: allow: the three operands enumerate the payload kinds this check has no target for; the enumeration is the definition
            if payload.tool == "game saves" || removal_step || is_openiv_package
            {
                continue;
            }
            let path = normalize_path(&payload.path);
            if path.is_empty()
            {
                continue;
            }
            let entry = owners
                .entry(path.to_ascii_lowercase())
                .or_insert_with(|| (path, BTreeSet::new()));
            entry.1.insert(id.clone());
        }
    }
    let mut collisions: Vec<ManualStepCollision> = owners
        .into_values()
        .filter(|(_, ids)| ids.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(path, ids)| ManualStepCollision {
            path,
            providers: ids.into_iter().collect(),
        })
        .collect();
    collisions.sort_by(|left, right| left.path.cmp(&right.path));
    return collisions;
}

/// One game file that two or more mods' external-tool steps would write.
/// OpenIV packages declare these in `assembly.xml`; steps the manager cannot
/// read (or tools that do not declare targets) contribute nothing.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepTarget
{
    /// `archive::destination`, e.g. `update/update.rpf::common/data/ai/weapons.meta`.
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod whose package the user decided to apply, when one is recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepTargetReport
{
    pub(crate) targets: Vec<ManualStepTarget>,
    /// Manifests that could not be read, so the caller knows the target list
    /// may be incomplete instead of assuming silence means no overlap.
    pub(crate) unreadable: Vec<String>,
}

/// One game file claimed twice in different ways: an enabled mod copies it, and
/// another enabled mod's external step (OpenIV) declares it writes the same
/// path. Load order cannot decide this — the step runs outside the manager and
/// overwrites whatever the copy produced — so it must be reported as a choice.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct CrossKindCollision
{
    pub(crate) target: String,
    /// Enabled mods that copy the file, in load order.
    pub(crate) copies: Vec<String>,
    /// Enabled mods whose external-tool steps declare the same file.
    pub(crate) steps: Vec<String>,
    /// The provider the user will use for this file, when one is recorded
    /// (`step-choice`); covers copy providers and step providers alike.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

impl CrossKindCollision
{
    /// Every provider that could deliver the file: copies first, then steps.
    pub(crate) fn providers(&self) -> Vec<String>
    {
        let mut providers = self.copies.clone();
        for step in &self.steps
        {
            if !providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(step))
            {
                providers.push(step.clone());
            }
        }
        return providers;
    }
}

fn apply_bootstrap_choices(
    collisions: &mut [BootstrapCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers, choices);
    }
}

/// Every game file claimed by both a copied root and an external-tool step.
/// Archive-internal step targets (`archive::destination`) and ModLoader virtual
/// paths are excluded: neither names a file another root copies to disk.
pub(crate) fn collect_cross_kind_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<CrossKindCollision>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let inventory = collect_manual_step_inventory(game_root, profile_name)?;
    let copies: Vec<(String, Vec<String>)> = index
        .entries
        .iter()
        .filter(|entry| !entry.target.to_ascii_lowercase().starts_with("modloader/"))
        .map(|entry| (entry.target.clone(), entry.providers.clone()))
        .collect();
    let mut collisions = cross_kind_collisions_from(&copies, &inventory.targets);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    if let Ok(profile) = read_profile_json(&profile_path)
    {
        apply_cross_kind_choices(&mut collisions, &step_choices_from_profile(&profile));
    }
    collisions.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(collisions);
}

fn cross_kind_collisions_from(
    copies: &[(String, Vec<String>)],
    steps: &[ManualStepTarget],
) -> Vec<CrossKindCollision>
{
    let copy_by_target: BTreeMap<String, Vec<String>> = copies
        .iter()
        .map(|(target, providers)| (target.to_ascii_lowercase(), providers.clone()))
        .collect();
    let mut collisions = Vec::new();
    for step in steps
    {
        let key = step.target.to_ascii_lowercase();
        if key.contains("::")
        {
            continue;
        }
        let Some(providers) = copy_by_target.get(&key)
        else
        {
            continue;
        };
        let mut steps = step.providers.clone();
        steps.sort();
        steps.dedup();
        collisions.push(CrossKindCollision {
            target: step.target.clone(),
            copies: providers.clone(),
            steps,
            chosen: None,
        });
    }
    return collisions;
}

fn apply_cross_kind_choices(
    collisions: &mut [CrossKindCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers(), choices);
    }
}

/// Every game file two enabled mods' external steps would write, read from the
/// packages' own manifests (OpenIV `.oiv` today). Removal and save steps are
/// excluded for the same reason they are excluded from path collisions.
pub(crate) fn collect_manual_step_targets(
    game_root: &Path,
    profile_name: &str,
) -> Result<ManualStepTargetReport, AppError>
{
    return collect_step_targets(
        game_root,
        profile_name,
        SingleProviderFilter::SharedOnly,
    );
}

/// Every game file an enabled mod's external steps declare they write, whether
/// or not another mod writes it too — the complete inventory for asset views.
pub(crate) fn collect_manual_step_inventory(
    game_root: &Path,
    profile_name: &str,
) -> Result<ManualStepTargetReport, AppError>
{
    return collect_step_targets(
        game_root,
        profile_name,
        SingleProviderFilter::Include,
    );
}

/// Record which mod's package the user will apply for one shared target. The
/// target must currently be shared and the mod must be one of its providers,
/// so a typo cannot silently create a decision for nothing.
pub(crate) fn set_step_choice(
    game_root: &Path,
    profile_name: &str,
    target: &str,
    mod_id: &str,
) -> Result<ManualStepTarget, AppError>
{
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let target = target.trim();
    if target.is_empty()
    {
        return Err(AppError::Usage(
            "step choice needs an external-tool target, copy-vs-step file, or duplicated bootstrap file".to_string(),
        ));
    }
    let resolved = match report
        .targets
        .into_iter()
        .find(|shared| shared.target.eq_ignore_ascii_case(target))
    {
        Some(shared) => (shared.target, shared.providers),
        None => resolve_non_step_choice_target(game_root, profile_name, target)?,
    };
    let Some(provider) = resolved
        .1
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(mod_id.trim()))
        .cloned()
    else {
        return Err(AppError::Usage(format!(
            "`{mod_id}` does not copy or write `{}` (providers: {})",
            resolved.0,
            resolved.1.join(", ")
        )));
    };
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("step_choices".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile step_choices field is not an object".to_string(),
        ));
    };
    object.insert(
        resolved.0.clone(),
        serde_json::Value::String(provider.clone()),
    );
    write_profile_json(game_root, &profile)?;
    return Ok(ManualStepTarget {
        target: resolved.0,
        providers: resolved.1,
        chosen: Some(provider),
    });
}

/// Whether a step-target inventory keeps targets with a single provider.
#[derive(Clone, Copy)]
enum SingleProviderFilter
{
    Include,
    SharedOnly,
}

impl SingleProviderFilter
{
    fn has_single_inclusion(self) -> bool
    {
        return matches!(self, SingleProviderFilter::Include);
    }
}

/// Resolve a decision target that is not a shared external-tool step: a
/// copy-vs-step file (providers are copies plus the step's mod) or a duplicated
/// runtime/bootstrap file (providers are the mods that ship it).
fn resolve_non_step_choice_target(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<(String, Vec<String>), AppError>
{
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    if let Some(collision) = cross_kind
        .into_iter()
        .find(|collision| collision.target.eq_ignore_ascii_case(target))
    {
        let providers = collision.providers();
        return Ok((collision.target, providers));
    }
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    let Some(collision) = bootstrap
        .into_iter()
        .find(|collision| collision.target.eq_ignore_ascii_case(target))
    else
    {
        return Err(AppError::Usage(format!(
            "`{target}` is not a shared external-tool target, copy-vs-step file, or duplicated bootstrap file in profile {profile_name}"
        )));
    };
    return Ok((collision.target, collision.providers));
}

/// Forget the decision for one target (matched case-insensitively), returning
/// the target text that was removed.
pub(crate) fn clear_step_choice(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<String, AppError>
{
    let target = target.trim();
    if target.is_empty()
    {
        return Err(AppError::Usage(
            "step choice needs an archive::destination target".to_string(),
        ));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let Some(object) = profile
        .extra
        .get_mut("step_choices")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no step choices"
        )));
    };
    let stored = object
        .keys()
        .find(|stored| stored.eq_ignore_ascii_case(target))
        .cloned();
    let Some(stored) = stored else {
        return Err(AppError::Usage(format!(
            "no step choice for `{target}` in profile {profile_name}"
        )));
    };
    object.remove(&stored);
    // Clearing the last decision removes the field entirely, so a profile the
    // user never annotated round-trips byte-identically.
    let empty = profile
        .extra
        .get("step_choices")
        .and_then(serde_json::Value::as_object)
        .map(|object| object.is_empty())
        .unwrap_or(false);
    if empty
    {
        profile.extra.remove("step_choices");
    }
    write_profile_json(game_root, &profile)?;
    return Ok(stored);
}


/// Apply recorded decisions to collisions; a choice naming a provider that no
/// longer copies or writes the file is ignored here and reported as stale by
/// `stale_step_choices`.
/// The recorded decision for a target, canonicalized to the provider spelling;
/// a choice naming a provider that no longer offers the file is ignored here
/// and reported as stale by `stale_step_choices`.
fn chosen_provider(
    target: &str,
    providers: &[String],
    choices: &BTreeMap<String, String>,
) -> Option<String>
{
    let chosen = choices.get(&target.to_ascii_lowercase())?;
    return providers
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(chosen))
        .cloned();
}

fn collect_step_targets(
    game_root: &Path,
    profile_name: &str,
    single_providers: SingleProviderFilter,
) -> Result<ManualStepTargetReport, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    let mut per_mod: Vec<(String, Vec<String>)> = Vec::new();
    let mut unreadable = Vec::new();
    for entry in &profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        let mut targets = Vec::new();
        for payload in &config.manual_payloads
        {
            // A removal or save step does not compete for a game file; the
            // path test also covers payloads imported before the tool was
            // classified as `uninstall`.
            let excluded_step = payload.tool == "uninstall"
                || payload.tool == "game saves"
                || is_uninstall_path(&payload.path);
            let is_openiv_package = payload.path.to_ascii_lowercase().ends_with(".oiv");
            if excluded_step || !is_openiv_package
            {
                continue;
            }
            let Some(source_root) = &config.source_root else {
                continue;
            };
            let package = source_root.join(&payload.path);
            match oiv_payload_targets(&package)
            {
                OivPayloadTargets::Found(found) => targets.extend(found),
                OivPayloadTargets::Unreadable => {
                    unreadable.push(format!("{} ({})", payload.path, config.id));
                }
            }
        }
        per_mod.push((config.id, targets));
    }
    let mut targets = manual_step_targets_from(&per_mod, single_providers);
    apply_step_choices(&mut targets, &step_choices_from_profile(&profile));
    return Ok(ManualStepTargetReport {
        targets,
        unreadable,
    });
}

fn manual_step_targets_from(
    per_mod: &[(String, Vec<String>)],
    single_providers: SingleProviderFilter,
) -> Vec<ManualStepTarget>
{
    let include_single_provider = single_providers.has_single_inclusion();
    let mut owners: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for (id, targets) in per_mod
    {
        for target in targets
        {
            let entry = owners
                .entry(target.to_ascii_lowercase())
                .or_insert_with(|| (target.clone(), BTreeSet::new()));
            entry.1.insert(id.clone());
        }
    }
    let mut shared: Vec<ManualStepTarget> = owners
        .into_values()
        .filter(|(_, ids)| include_single_provider || ids.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(target, ids)| ManualStepTarget {
            target,
            providers: ids.into_iter().collect(),
            chosen: None,
        })
        .collect();
    shared.sort_by(|left, right| left.target.cmp(&right.target));
    return shared;
}

/// The profile's per-target decisions for shared external-tool steps:
/// `archive::destination` → mod id whose package should be applied. The
/// manager never applies the steps itself; the map records the user's choice
/// so every report agrees and resolved targets stop being reported as
/// undecided.
fn step_choices_from_profile(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return profile
        .extra
        .get("step_choices")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(target, chosen)| {
                    chosen
                        .as_str()
                        .map(|chosen| (target.to_ascii_lowercase(), chosen.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
}

/// One undecided shared external-tool target with the provider a file copy
/// would keep: the enabled mod latest in load order, the same rule file
/// conflicts use. The manager never applies these steps itself; a suggestion
/// only names what the recorded decision would be.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepSuggestion
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    pub(crate) suggested: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepSuggestionReport
{
    pub(crate) profile: String,
    /// Shared external-tool targets in the profile, decided or not.
    pub(crate) shared: usize,
    pub(crate) undecided: usize,
    pub(crate) suggestions: Vec<StepSuggestion>,
}

/// Every shared external-tool target still lacking a recorded decision, with
/// the load-order-latest provider suggested for each. Targets the user already
/// decided are left alone, so a partial decision set is never overwritten.
pub(crate) fn suggest_step_choices(
    game_root: &Path,
    profile_name: &str,
) -> Result<StepSuggestionReport, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let load_orders = profile_load_orders(&profile);
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let shared = report.targets.len();
    let mut suggestions = Vec::new();
    for target in report.targets
    {
        if target.chosen.is_some()
        {
            continue;
        }
        let Some(suggested) = latest_provider(&target.providers, &load_orders) else {
            continue;
        };
        suggestions.push(StepSuggestion {
            target: target.target,
            providers: target.providers,
            suggested,
        });
    }
    return Ok(StepSuggestionReport {
        profile: profile_name.to_string(),
        shared,
        undecided: suggestions.len(),
        suggestions,
    });
}

fn profile_load_orders(profile: &ProfileJson) -> BTreeMap<String, i32>
{
    return profile
        .mods
        .iter()
        .map(|entry| (entry.id.clone(), entry.load_order))
        .collect();
}

fn latest_provider(providers: &[String], load_orders: &BTreeMap<String, i32>) -> Option<String>
{
    return providers
        .iter()
        .max_by(|left, right| {
            let left_key = (load_orders.get(*left).copied().unwrap_or_default(), *left);
            let right_key = (
                load_orders.get(*right).copied().unwrap_or_default(),
                *right,
            );
            left_key.cmp(&right_key)
        })
        .cloned();
}

/// Record every suggested decision in one profile write and return how many
/// were recorded.
pub(crate) fn apply_step_suggestions(
    game_root: &Path,
    profile_name: &str,
    suggestions: &[StepSuggestion],
) -> Result<usize, AppError>
{
    if suggestions.is_empty()
    {
        return Ok(0);
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("step_choices".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile step_choices field is not an object".to_string(),
        ));
    };
    for suggestion in suggestions
    {
        object.insert(
            suggestion.target.clone(),
            serde_json::Value::String(suggestion.suggested.clone()),
        );
    }
    write_profile_json(game_root, &profile)?;
    return Ok(suggestions.len());
}

/// `step_choices` entries that no longer match profile content: the target is
/// not shared any more, or the recorded mod no longer writes it. Such a
/// decision does nothing, yet the stored map looks like a resolved conflict.
pub(crate) fn stale_step_choices(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let choices = step_choices_from_profile(&profile);
    if choices.is_empty()
    {
        return Ok(Vec::new());
    }
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    let shared_by_lower: BTreeMap<String, &ManualStepTarget> = report
        .targets
        .iter()
        .map(|target| (target.target.to_ascii_lowercase(), target))
        .collect();
    let cross_by_lower: BTreeMap<String, &CrossKindCollision> = cross_kind
        .iter()
        .map(|collision| (collision.target.to_ascii_lowercase(), collision))
        .collect();
    let bootstrap_by_lower: BTreeMap<String, &BootstrapCollision> = bootstrap
        .iter()
        .map(|collision| (collision.target.to_ascii_lowercase(), collision))
        .collect();
    let mut problems = Vec::new();
    for (target, chosen) in choices
    {
        if let Some(shared) = shared_by_lower.get(&target)
        {
            let provider_exists = shared
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer writes it (providers: {})",
                    shared.target,
                    shared.providers.join(", ")
                ));
            }
            continue;
        }
        // A copy-vs-step decision is valid against the union of copy and step
        // providers.
        if let Some(collision) = cross_by_lower.get(&target)
        {
            let providers = collision.providers();
            let provider_exists = providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer copies or writes it (providers: {})",
                    collision.target,
                    providers.join(", ")
                ));
            }
            continue;
        }
        // A runtime/bootstrap decision is valid against the mods that ship it.
        if let Some(collision) = bootstrap_by_lower.get(&target)
        {
            let provider_exists = collision
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer ships it (providers: {})",
                    collision.target,
                    collision.providers.join(", ")
                ));
            }
            continue;
        }
        problems.push(format!(
            "step choice for `{target}` names no shared external-tool target, copy-vs-step file, or duplicated bootstrap file in profile {profile_name}"
        ));
    }
    return Ok(problems);
}

/// Attach the profile's decisions to the shared targets, keyed
/// case-insensitively so a target's stored spelling cannot hide a decision.
fn apply_step_choices(targets: &mut [ManualStepTarget], choices: &BTreeMap<String, String>)
{
    let by_lower: BTreeMap<String, &String> = choices
        .iter()
        .map(|(target, chosen)| (target.to_ascii_lowercase(), chosen))
        .collect();
    for target in targets.iter_mut()
    {
        target.chosen = by_lower
            .get(&target.target.to_ascii_lowercase())
            .map(|chosen| (*chosen).clone());
    }
}

/// `winners` patterns that decide nothing: one that matches no file the
/// profile installs, or whose named mod provides none of the files it matches,
/// so a run leaves them to load order. Harmless to a run, but usually a typo, a
/// file named without the folder it lands in (`modloader/<folder>/...`), or a
/// rule left behind after a mod changed.
pub(crate) fn idle_winner_rules(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let winners = profile_winner_map(game_root, profile_name)?;
    if winners.is_empty()
    {
        return Ok(Vec::new());
    }
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let mut idle = Vec::new();
    for (pattern, winner) in &winners
    {
        let matched: Vec<_> = index
            .entries
            .iter()
            .filter(|entry| is_winner_pattern_match(pattern, &entry.target))
            .collect();
        if matched.is_empty()
        {
            let warning = unmatched_winner_rule(pattern, &index.entries);
            idle.push(warning);
            continue;
        }
        let provides_any = matched.iter().any(|entry| {
            entry
                .providers
                .iter()
                .any(|id| id.eq_ignore_ascii_case(winner))
        });
        if !matched.is_empty() && !provides_any
        {
            idle.push(format!(
                "winner `{pattern}` names `{winner}`, which provides none of the {} file(s) it matches; the rule decides nothing and they go by load order",
                matched.len()
            ));
        }
    }
    return Ok(idle);
}

/// The warning for a winner pattern that matches no file the profile
/// installs, naming where a file it spells without its folder lands.
fn unmatched_winner_rule(pattern: &str, entries: &[ContentEntry]) -> String
{
    let suffix = format!("/{}", pattern.trim().trim_start_matches('/').replace('\\', "/").to_ascii_lowercase());
    let landing = entries
        .iter()
        .find(|entry| entry.target.to_ascii_lowercase().ends_with(&suffix))
        .map(|entry| entry.target.as_str());
    return match landing
    {
        Some(target) => format!(
            "winner `{pattern}` matches no file this profile installs, so it decides nothing: the file lands at `{target}`; name it that way, or by its bare file name to match it in every folder"
        ),
        None => format!("winner `{pattern}` matches no file this profile installs, so it decides nothing"),
    };
}

const MAX_DISAGREEMENTS: usize = 3;
/// Problems with a profile's `winners` overrides that would silently stop a file
/// from being copied. A run lets a claim decide only among a file's providers,
/// so a pattern naming a mod that lacks a file leaves that file to load order
/// (it is copied); what does stop a copy is two patterns naming different
/// providers of the same target, which suppress each other.
pub(crate) fn winner_override_problems(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let winners = profile_winner_map(game_root, profile_name)?;
    if winners.is_empty()
    {
        return Ok(Vec::new());
    }
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let mut problems = Vec::new();
    let mut disagreements = 0usize;
    for entry in &index.entries
    {
        let all_claims = winner_claims(&winners, &entry.target);
        let claims: Vec<String> = effective_claims(&entry.providers, &all_claims)
            .into_iter()
            .cloned()
            .collect();
        let Some(first) = claims.first() else {
            continue;
        };
        if claims
            .iter()
            .all(|claim| claim.eq_ignore_ascii_case(first))
        {
            continue;
        }
        disagreements += 1;
        if disagreements <= MAX_DISAGREEMENTS
        {
            problems.push(format!(
                "winner patterns disagree on `{}`: {}; no mod would copy it",
                entry.target,
                claims.join(", ")
            ));
        }
    }
    if disagreements > MAX_DISAGREEMENTS
    {
        problems.push(format!(
            "{} more target(s) have disagreeing winner patterns",
            disagreements - MAX_DISAGREEMENTS
        ));
    }
    return Ok(problems);
}

/// Saints Row hazards visible from content alone: SR2 `Mods/` content that
/// Juiced is not installed to load, and wholesale vanilla `.vpp_pc` replacements
/// (huge backups, all-or-nothing changes).
pub(crate) fn collect_saints_row_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut mods_files = 0usize;
    let mut archives: Vec<String> = Vec::new();
    let mut display_ini: Vec<String> = Vec::new();
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.starts_with("mods/")
        {
            // Identity (adopted) Mods content also needs Juiced to load, so the
            // Juiced check counts every provider, not just copying ones.
            mods_files += 1;
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        if target.ends_with(".vpp_pc")
        {
            // Root archives (SR2) and nested ones (SR3 packfiles/pc, Remastered
            // cache/) are all wholesale replacements.
            archives.push(entry.target.clone());
        }
        if target == "display.ini"
        {
            display_ini.extend(providers);
        }
    }
    let juiced = game_root.join("Juiced").is_dir()
        || game_root.join("JuicedPatch.exe").is_file()
        || game_root.join("JuicedSteamXDel.bat").is_file();
    let requires_patcher = discover_install_at(game_root)
        .map(|install| install.adapter.has_patcher_requirement())
        .unwrap_or(false);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if requires_patcher && mods_files > 0 && !juiced
    {
        warnings.push(format!(
            "this profile deploys {mods_files} file(s) under Mods/ but the Juiced patch was not found; SR2 will not load them"
        ));
    }
    if !archives.is_empty()
    {
        archives.sort();
        archives.dedup();
        let sample: Vec<String> = archives.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} vanilla .vpp_pc archive(s) are replaced wholesale ({}); each is backed up first and changes are all-or-nothing",
            archives.len(),
            sample.join(", ")
        ));
    }
    if !display_ini.is_empty()
    {
        display_ini.sort();
        display_ini.dedup();
        warnings.push(format!(
            "{} mod(s) provide display.ini ({}); only the last copied one is used and it overwrites the game's video settings",
            display_ini.len(),
            display_ini.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

/// Adopted mods point at the live game folders; their files already are the
/// destination, so they never copy and cannot "replace" anything in a run.
/// Manager libraries also live under the game root, so the state dir is excluded.
fn identity_mod_ids<'a>(mods: &'a [IndexedMod], game_root: &Path) -> BTreeSet<&'a str>
{
    let state = state_directory(game_root);
    return mods
        .iter()
        .filter(|indexed| {
            indexed.source_root.starts_with(game_root)
                && !indexed.source_root.starts_with(&state)
        })
        .map(|indexed| indexed.id.as_str())
        .collect();
}

/// GTA V hazards visible from content alone: replaced executables or the update
/// archive, and mod content whose ScriptHookV/dotnet loaders are missing.
pub(crate) fn collect_gta_v_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut commandline: Vec<String> = Vec::new();
    let mut asi_files = 0usize;
    let mut net_scripts = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.ends_with(".asi")
        {
            asi_files += 1;
        }
        if target.ends_with(".net.dll")
        {
            net_scripts += 1;
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gta5.exe" => warnings.push(format!(
                "{} replaces GTA5.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "gta5_enhanced.exe" => warnings.push(format!(
                "{} replaces GTA5_Enhanced.exe; the run backs it up and cleanup restores it",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays and other edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let asi_loader = game_root.join("dinput8.dll").is_file() || game_root.join("version.dll").is_file();
    if asi_files > 0 && !asi_loader
    {
        warnings.push(format!(
            "this profile deploys {asi_files} .asi file(s) but no ASI loader (dinput8.dll or version.dll) is in the game root; ScriptHookV and .asi mods will not load"
        ));
    }
    if !commandline.is_empty()
    {
        commandline.sort();
        commandline.dedup();
        warnings.push(format!(
            "{} mod(s) provide commandline.txt ({}); only the last copied one is used and it overrides the launch flags this profile sets",
            commandline.len(),
            commandline.join(", ")
        ));
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // condition-shape: allow: the operands state one fact about the deployed mods and the game root; a predicate name would restate the conjunction
    if asi_files > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookV.dll").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookV.dll")
    {
        warnings.push(
            "ScriptHookV.dll is missing; .asi mods and ScriptHookVDotNet scripts will not load"
                .to_string(),
        );
    }
    // condition-shape: allow: the operands state one fact about the deployed scripts and the game root; a predicate name would restate the conjunction
    if net_scripts > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookVDotNet.asi").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookVDotNet.asi")
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookVDotNet script(s) but ScriptHookVDotNet.asi is not in the game root; they will not load"
        ));
    }
    let layered = layered_overlay_conflicts(&targets);
    if !layered.is_empty()
    {
        let sample: Vec<String> = layered.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} file(s) exist both in the base tree and under update/; the update/ overlay wins at runtime (examples: {})",
            layered.len(),
            sample.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

pub(crate) fn collect_gta_iv_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    // Adopted mods point at the live game folders; their files already are the
    // destination, so they never copy and cannot "replace" anything in a run.
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut commandline: Vec<String> = Vec::new();
    let mut plugin_files = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.starts_with("plugins/")
        {
            plugin_files += 1;
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gtaiv.exe" => warnings.push(format!(
                "{} replaces GTAIV.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays (FusionFix etc.) and other mods' edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // ASI plugins load only through a proxy loader at the game root. A loader
    // the profile itself deploys is there while the game runs.
    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            game_root.join(name).is_file()
                || game_root
                    .join("plugins")
                    .join(name)
                    .is_file()
                || is_deployed_by_run(&targets, &["", "plugins"], name)
        })
    };
    if plugin_files > 0 && !loader_present(&["dinput8.dll", "dsound.dll"])
    {
        warnings.push(format!(
            "this profile deploys {plugin_files} file(s) under plugins/ but no ASI loader (dinput8.dll or dsound.dll) is in the game root; none will load"
        ));
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("dinput8.dll").is_file() && game_root.join("dsound.dll").is_file()
    {
        warnings.push(
            "both dinput8.dll and dsound.dll ASI loaders are present; plugins can load twice — keep only one"
                .to_string(),
        );
    }
    // ScriptHookDotNet scripts load only through their loader pair.
    let net_scripts = index
        .entries
        .iter()
        .filter(|entry| entry.target.to_ascii_lowercase().ends_with(".net.dll"))
        .count();
    if net_scripts > 0 && !loader_present(&["ScriptHookDotNet.asi"])
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookDotNet script(s) but ScriptHookDotNet.asi is not in plugins/ or the game root; they will not load"
        ));
    }
    else if net_scripts > 0 && !loader_present(&["ScriptHook.dll"])
    {
        warnings.push(
            "ScriptHook.dll is missing; ScriptHookDotNet scripts will not load".to_string(),
        );
    }
    if !commandline.is_empty()
    {
        commandline.sort();
        commandline.dedup();
        warnings.push(format!(
            "{} mod(s) provide commandline.txt ({}); only the last copied one is used and it overrides the launch flags this profile sets",
            commandline.len(),
            commandline.join(", ")
        ));
    }
    // CE loads update/ over the base tree, so a base copy of an update/ path is
    // dead weight at best and usually a stale duplicate.
    let layered = layered_overlay_conflicts(&targets);
    if !layered.is_empty()
    {
        let sample: Vec<String> = layered.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} file(s) exist both in the base tree and under update/; the update/ overlay wins at runtime (examples: {})",
            layered.len(),
            sample.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

/// Whether a rule applies to the enabled `ids`. Each `when` token names a
/// different mod (one mod matching two tokens is one mod, not the pair the
/// rule is about), and `unless` asks about another mod: the mods the rule is
/// about cannot satisfy it themselves, as `proper_fixes_for_rosa_evolved`
/// would satisfy `unless: rosa_evolved`. The rule applies when some
/// assignment of distinct mods to its `when` tokens leaves no other mod
/// matching an `unless` token.
fn is_rule_match(rule: &super::rules::CompatRule, ids: &BTreeSet<String>) -> bool
{
    if rule.when.is_empty()
    {
        return false;
    }
    let ids: Vec<&String> = ids.iter().collect();
    let unless_satisfied_by_another = |assigned: &[usize]| {
        return rule.unless.iter().any(|token| {
            ids.iter()
                .enumerate()
                .any(|(index, id)| !assigned.contains(&index) && is_id_match(id, token))
        });
    };
    return has_distinct_assignment(&rule.when, &ids, &mut Vec::new(), &|assigned| {
        !unless_satisfied_by_another(assigned)
    });
}

/// Rule evidence plus the enabled mod ids the rule matched. A blocker that
/// says "do not enable both" is only actionable when it names which two.
fn rule_evidence(rule: &super::rules::CompatRule, ids: &BTreeSet<String>) -> Vec<String>
{
    let mut evidence = rule.evidence.clone();
    let matched: Vec<&String> = ids
        .iter()
        .filter(|id| {
            rule.when.iter().any(|token| is_id_match(id, token))
                || rule.target.iter().any(|token| is_id_match(id, token))
        })
        .collect();
    if !matched.is_empty()
    {
        let matched: Vec<&str> = matched.iter().map(|id| id.as_str()).collect();
        evidence.push(format!("enabled: {}", matched.join(", ")));
    }
    return evidence;
}

/// The one mod-id token matcher for catalog rules and a mod's own
/// `requires`/`conflicts`. A bare token is a family match (`rosa_evolved`
/// finds `rosa_evolved_june`); `=name` is one exact id, needed when one mod id
/// contains another (`proper_fixes` inside `proper_fixes_for_rosa_evolved`).
pub(crate) fn is_id_match(id: &str, token: &str) -> bool
{
    let token = token.trim();
    if let Some(exact) = token.strip_prefix('=')
    {
        return id.eq_ignore_ascii_case(exact.trim());
    }
    return id.to_ascii_lowercase().contains(&token.to_ascii_lowercase());
}

fn rule_finding(rule: &super::rules::CompatRule, evidence: Vec<String>) -> CompatFinding
{
    return CompatFinding {
        rule: rule.id.clone(),
        kind: rule.kind.clone(),
        severity: rule.severity.clone(),
        message: rule.message.clone(),
        evidence,
        fix: rule.fix.as_ref().map(|fix| CompatFix {
            kind: fix.kind.clone(),
            file: fix.file.clone(),
            above: fix.above.clone(),
            below: fix.below.clone(),
        }),
    };
}

fn has_library_file(game_root: &Path, mod_id: &str, file: &str) -> bool
{
    let source = state_directory(game_root)
        .join("library")
        .join(mod_id)
        .join("source");
    return collect_files_recursive(&source)
        .map(|files| {
            files.iter().any(|path| {
                path.file_name()
                    .and_then(OsStr::to_str)
                    .map(|name| name.eq_ignore_ascii_case(file))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
}

fn has_profile_file_ignore(game_root: &Path, profile_name: &str, file: &str) -> bool
{
    let entries = profile_ignore_entries(game_root, profile_name);
    return crate::planning::should_skip_file(&entries, Path::new(file));
}

/// Every `IgnoreFiles` entry ModLoader applies to the profile, matched the way
/// ModLoader matches them (globs against the name or mod-relative path): the
/// profile's own list, which a run writes into the ini, and the ini's entries.
fn profile_ignore_entries(game_root: &Path, profile_name: &str) -> Vec<String>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut entries: Vec<String> = read_profile_json(&profile_path)
        .ok()
        .and_then(|profile| profile.extra.get("ignore_files").cloned())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect();
    let ini = crate::planning::read_modloader_ini(game_root).unwrap_or_default();
    let ini_entries = modloader_ini_ignore_entries(&ini, profile_name);
    entries.extend(ini_entries);
    return entries;
}

/// The entries ModLoader itself ignores for this profile: the `IgnoreFiles`
/// of the manager's profile and of the user's active profile it inherits. A
/// mention anywhere else in the ini ignores nothing.
fn modloader_ini_ignore_entries(ini: &str, profile_name: &str) -> Vec<String>
{
    let headers = [
        crate::planning::modloader_managed_profile_name(profile_name),
        crate::planning::modloader_active_profile(ini),
    ]
    .map(|profile| format!("[Profiles.{profile}.IgnoreFiles]"));
    let mut entries: Vec<String> = Vec::new();
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']')
        {
            in_section = headers.iter().any(|header| header.eq_ignore_ascii_case(line));
            continue;
        }
        if in_section && !line.is_empty()
        {
            entries.push(line.to_string());
        }
    }
    return entries;
}

/// GTA IV hazards visible from content alone: a mod-provided `commandline.txt`
/// (replaces the player's launch flags), a replaced `GTAIV.exe` (version swap),
/// and whole-file `update.rpf` replacements (no merge with loose overlays).
/// Whether a run of the profile puts `name` in one of `folders` (relative to
/// the game root, `""` for the root itself). A loader imported as a mod is
/// there while the game runs, though cleanup removes it between runs. A
/// loader proxy is never copied by a run, so it counts only on disk.
pub(crate) fn is_deployed_by_run(targets: &BTreeSet<String>, folders: &[&str], name: &str) -> bool
{
    if is_runtime_layer_file(Path::new(name))
    {
        return false;
    }
    let name = name.to_ascii_lowercase();
    return folders.iter().any(|folder| {
        let target = if folder.is_empty()
        {
            name.clone()
        }
        else
        {
            format!("{folder}/{name}")
        };
        return targets.contains(&target);
    });
}

/// Paths provided both in the base tree and under `update/`, where GTA IV's
/// overlay makes the `update/` copy win at runtime. Returns the winning paths.
fn layered_overlay_conflicts(targets: &BTreeSet<String>) -> Vec<String>
{
    let mut conflicts = Vec::new();
    for target in targets
    {
        if let Some(rest) = target.strip_prefix("update/")
            && targets.contains(rest)
        {
            conflicts.push(format!("update/{rest}"));
        }
    }
    conflicts.sort();
    conflicts.dedup();
    return conflicts;
}

/// Whether distinct entries of `ids` can be assigned to every token (in
/// order) such that `accept` holds for the assignment. Rules have a couple of
/// tokens, so a small backtracking search suffices.
fn has_distinct_assignment(
    tokens: &[String],
    ids: &[&String],
    assigned: &mut Vec<usize>,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    accept: &dyn Fn(&[usize]) -> bool,
) -> bool
{
    let Some((token, rest)) = tokens.split_first() else {
        return accept(assigned);
    };
    for (index, id) in ids.iter().enumerate()
    {
        if assigned.contains(&index) || !is_id_match(id, token)
        {
            continue;
        }
        assigned.push(index);
        let found = has_distinct_assignment(rest, ids, assigned, accept);
        assigned.pop();
        if found
        {
            return true;
        }
    }
    return false;
}

#[cfg(test)]
mod tests
{
    use super::*;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order


    #[test]
    fn two_openiv_packages_with_one_file_name_do_not_collide()
    {
        // Unrelated mods often name their OpenIV package `Install.oiv`. The
        // name says nothing about where it writes (its assembly does, and
        // those targets are compared on their own), so two of them were a
        // false "apply one" warning.
        let installer = |path: &str| ManualPayload {
            path: path.to_string(),
            tool: "OpenIV".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
        let first = vec![installer("Install.oiv")];
        let second = vec![installer("install.OIV")];
        let mods = vec![("a".to_string(), first.as_slice()), ("b".to_string(), second.as_slice())];

        assert!(manual_step_collisions_from(&mods).is_empty());
    }

    #[test]
    fn shared_external_tool_paths_are_reported_as_collisions()
    {
        let payload = |path: &str| ManualPayload {
            path: path.to_string(),
            tool: "OpenIV".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
        let first = vec![
            payload("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img"),
            payload("unique.img"),
        ];
        let second = vec![payload(
            "UPDATE/gtaiv.eflc.fusionfix/iv/GTAIV.FusionFix.img",
        )];
        let uninstall = vec![ManualPayload {
            path: "update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img".to_string(),
            tool: "uninstall".to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        }];
        let mods = vec![
            ("a".to_string(), first.as_slice()),
            ("b".to_string(), second.as_slice()),
            ("c".to_string(), uninstall.as_slice()),
        ];
        let collisions = manual_step_collisions_from(&mods);
        assert_eq!(collisions.len(), 1, "only the shared install path collides");
        assert_eq!(
            collisions[0].providers,
            vec!["a".to_string(), "b".to_string()],
            "uninstallers are removal steps, not shared targets"
        );
    }

    #[test]
    fn a_copied_file_and_an_external_step_on_the_same_target_collide()
    {
        let copies = vec![
            (
                "pc/data/timecyclemodifiers2.dat".to_string(),
                vec![
                    "simple_enb".to_string(),
                    "responsive_plus_gta_iv".to_string(),
                ],
            ),
            ("plugins/only.asi".to_string(), vec!["only".to_string()]),
        ];
        // Real GTA IV evidence: the case differs and the path is a game file.
        let steps = vec![
            ManualStepTarget {
                target: "PC/Data/TimecycleModifiers2.dat".to_string(),
                providers: vec!["rivers_of_blood".to_string()],
                chosen: None,
            },
            ManualStepTarget {
                target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                providers: vec!["only".to_string()],
                chosen: None,
            },
        ];
        let collisions = cross_kind_collisions_from(&copies, &steps);
        assert_eq!(
            collisions.len(),
            1,
            "only a game file both claimed by a copy and a step collides"
        );
        assert_eq!(collisions[0].target, "PC/Data/TimecycleModifiers2.dat");
        assert_eq!(
            collisions[0].copies,
            vec!["simple_enb".to_string(), "responsive_plus_gta_iv".to_string()]
        );
        assert_eq!(collisions[0].steps, vec!["rivers_of_blood".to_string()]);
    }

    #[test]
    fn duplicate_bootstrap_files_are_reported_once_per_provider()
    {
        let per_mod = vec![
            (
                "sa_essentials_pack".to_string(),
                vec![
                    "vorbisFile.dll".to_string(),
                    "vorbisHooked.dll".to_string(),
                ],
            ),
            (
                "silents_asi_loader_13".to_string(),
                vec![
                    "VORBISFILE.DLL".to_string(),
                    "vorbisHooked.dll".to_string(),
                ],
            ),
            ("solo".to_string(), vec!["d3d9.dll".to_string()]),
        ];
        let mut collisions = bootstrap_collisions_from(&per_mod);
        assert_eq!(collisions.len(), SAMPLE_FILE_COUNT, "a single-provider file is not a collision");
        assert_eq!(collisions[0].target, "vorbisFile.dll");
        assert_eq!(
            collisions[0].providers,
            vec![
                "sa_essentials_pack".to_string(),
                "silents_asi_loader_13".to_string()
            ],
            "providers stay in load order and are not repeated"
        );
        assert_eq!(collisions[1].target, "vorbisHooked.dll");

        let mut choices = BTreeMap::new();
        choices.insert(
            "vorbisfile.dll".to_string(),
            "SILENTS_ASI_LOADER_13".to_string(),
        );
        apply_bootstrap_choices(&mut collisions, &choices);
        assert_eq!(
            collisions[0].chosen.as_deref(),
            Some("silents_asi_loader_13"),
            "the recorded provider is canonicalized"
        );
        assert_eq!(collisions[1].chosen, None, "an unchecked file stays undecided");
    }

    #[test]
    fn explain_queries_match_duplicated_runtime_names()
    {
        assert!(is_target_query_match("modloader.asi", "modloader.asi"));
        assert!(is_target_query_match("vorbisFile.dll", "vorbisfile.dll"));
        assert!(is_target_query_match("plugins/d3d9.dll", "d3d9.dll"));
        assert!(!is_target_query_match("vorbisFile.dll", "d3d9.dll"));
    }

    #[test]
    fn recorded_choices_apply_to_copy_and_step_collisions()
    {
        let mut collisions = vec![CrossKindCollision {
            target: "pc/data/timecyclemodifiers2.dat".to_string(),
            copies: vec!["earlier".to_string()],
            steps: vec!["stepper".to_string()],
            chosen: None,
        }];
        assert_eq!(
            collisions[0].providers(),
            vec!["earlier".to_string(), "stepper".to_string()],
            "a choice may name either half"
        );
        let mut choices = BTreeMap::new();
        choices.insert(
            "PC/Data/TimecycleModifiers2.dat".to_ascii_lowercase(),
            "Stepper".to_string(),
        );
        apply_cross_kind_choices(&mut collisions, &choices);
        assert_eq!(
            collisions[0].chosen.as_deref(),
            Some("stepper"),
            "the stored decision uses the provider's canonical spelling"
        );
        choices.insert(
            "pc/data/timecyclemodifiers2.dat".to_string(),
            "gone".to_string(),
        );
        apply_cross_kind_choices(&mut collisions, &choices);
        assert_eq!(collisions[0].chosen, None, "a stale provider name is not applied");
    }

    #[test]
    fn winner_overrides_decide_the_reported_winner()
    {
        let providers = vec!["earlier".to_string(), "later".to_string()];
        assert_eq!(
            pick_effective_winner(&providers, &[]).as_deref(),
            Some("later")
        );
        assert_eq!(
            pick_effective_winner(&providers, &["earlier".to_string()]).as_deref(),
            Some("earlier")
        );
        // Provider spelling wins over the override's casing.
        assert_eq!(
            pick_effective_winner(&providers, &["EARLIER".to_string()]).as_deref(),
            Some("earlier")
        );
        // A claim by a mod that does not provide the target decides nothing,
        // as in a run: load order picks the winner.
        assert_eq!(
            pick_effective_winner(&providers, &["missing".to_string()]).as_deref(),
            Some("later")
        );
        assert_eq!(
            pick_effective_winner(&providers, &["missing".to_string(), "earlier".to_string()])
                .as_deref(),
            Some("earlier"),
            "only the providing claim counts"
        );
        // Two providers claimed by disagreeing patterns suppress each other.
        assert_eq!(
            pick_effective_winner(
                &providers,
                &["earlier".to_string(), "later".to_string()]
            ),
            None
        );
    }

    #[test]
    fn provider_differences_report_the_lines_each_copy_sets()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-diff-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).expect("create fixture");
        fs::create_dir_all(&new_root).expect("create fixture");
        fs::write(
            old_root.join("alsoft.ini"),
            "# old copy\nformat=int16\n[general]\nshared=1\n",
        )
        .expect("write fixture");
        fs::write(
            new_root.join("alsoft.ini"),
            "# new copy\nformat=float32\n[general]\nshared=1\n",
        )
        .expect("write fixture");
        let root_json = || ModInstallRootJson {
            source: ".".to_string(),
            target: ".".to_string(),
            kind: "direct_managed".to_string(),
            enabled: true,
            optional: false,
        };
        let mods = vec![
            IndexedMod {
                id: "old".to_string(),
                skip_files: Vec::new(),
                source_root: old_root,
                roots: vec![root_json()],
            },
            IndexedMod {
                id: "new".to_string(),
                skip_files: Vec::new(),
                source_root: new_root,
                roots: vec![root_json()],
            },
        ];
        let differences = provider_differences(
            &mods,
            "alsoft.ini",
            &["old".to_string(), "new".to_string()],
            "new",
        );

        assert_eq!(differences.len(), SAMPLE_FILE_COUNT);
        assert_eq!(differences[0].role, "winner");
        assert_eq!(differences[0].mod_id, "new");
        let loser = &differences[1];
        assert_eq!(loser.mod_id, "old");
        assert_eq!(loser.comparison, "text");
        assert!(
            loser
                .winner_lines
                .iter()
                .any(|line| line.text == "format=float32")
        );
        assert!(
            loser
                .loser_lines
                .iter()
                .any(|line| line.text == "format=int16")
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn conflict_summary_counts_wins_and_losses_per_mod()
    {
        let conflict = |winner: &str, providers: &[&str]| ProfileConflict {
            target: "modloader/shared/settings.ini".to_string(),
            providers: providers.iter().map(|id| id.to_string()).collect(),
            winner: winner.to_string(),
            winner_override: None,
            protected: None,
            documentation: false,
            mergeable: false,
        };
        let overridden = |winner: &str, providers: &[&str]| ProfileConflict {
            winner_override: Some(winner.to_string()),
            ..conflict(winner, providers)
        };
        let summary = summarize_conflicts(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            conflict("", &["a", "b"]),
        ]);

        assert_eq!(summary.len(), SAMPLE_FILE_COUNT);
        // The mod that only loses sorts first: it is the ordering candidate.
        assert_eq!(summary[0].mod_id, "b");
        assert_eq!(summary[0].wins, 0);
        assert_eq!(summary[0].losses, SAMPLE_FILE_COUNT);
        assert_eq!(summary[0].undecided, 1);
        assert_eq!(summary[1].mod_id, "a");
        assert_eq!(summary[1].wins, SAMPLE_FILE_COUNT);
        assert_eq!(summary[1].losses, 0);
        assert_eq!(summary[1].undecided, 1);

        let pairs = summarize_conflict_pairs(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            conflict("c", &["a", "b", "c"]),
            conflict("", &["a", "b"]),
        ]);
        assert_eq!(pairs.len(), SAMPLE_PAIR_COUNT);
        assert_eq!(pairs[0].winner, "a");
        assert_eq!(pairs[0].loser, "b");
        assert_eq!(pairs[0].files, SAMPLE_FILE_COUNT);
        assert_eq!(pairs[1].winner, "c");
        assert_eq!(pairs[1].loser, "a");
        assert_eq!(pairs[1].files, 1);

        // A target fixed by a `winners` override cannot be flipped by order, so
        // it is not counted in a pair; it still counts in the mod wins/losses.
        let pairs = summarize_conflict_pairs(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            overridden("b", &["a", "b"]),
        ]);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].files, SAMPLE_FILE_COUNT);
        let summary = summarize_conflicts(&[overridden("b", &["a", "b"])]);
        assert_eq!(summary[0].mod_id, "a");
        assert_eq!(summary[0].losses, 1);
        assert_eq!(summary[1].mod_id, "b");
        assert_eq!(summary[1].wins, 1);
    }

    #[test]
    fn step_summary_reports_decided_and_suggested_counts()
    {
        let report = StepSuggestionReport {
            profile: "p".to_string(),
            shared: SAMPLE_SHARED,
            undecided: SAMPLE_UNDECIDED,
            suggestions: vec![
                StepSuggestion {
                    target: "update/update.rpf::one".to_string(),
                    providers: vec!["a".to_string(), "b".to_string()],
                    suggested: "b".to_string(),
                },
                StepSuggestion {
                    target: "update/update.rpf::two".to_string(),
                    providers: vec!["a".to_string(), "b".to_string()],
                    suggested: "b".to_string(),
                },
                StepSuggestion {
                    target: "update/update.rpf::three".to_string(),
                    providers: vec!["c".to_string(), "d".to_string()],
                    suggested: "c".to_string(),
                },
            ],
        };
        let summary = summarize_step_suggestions(&report);
        assert_eq!(summary.shared, SAMPLE_SHARED);
        assert_eq!(summary.decided, 1);
        assert_eq!(summary.undecided, SAMPLE_UNDECIDED);
        assert_eq!(summary.suggested_providers.len(), SAMPLE_FILE_COUNT);
        assert_eq!(summary.suggested_providers[0].mod_id, "b");
        assert_eq!(summary.suggested_providers[0].targets, SAMPLE_FILE_COUNT);
        assert_eq!(summary.suggested_providers[1].mod_id, "c");
        assert_eq!(summary.suggested_providers[1].targets, 1);
    }

    #[test]
    fn preferring_a_pair_moves_the_loser_after_the_winner()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prefer-pair-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "b", "enabled": true, "load_order": 0, "config": "b.json"},
                {"id": "a", "enabled": true, "load_order": 1, "config": "a.json"},
            ]
        });
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            serde_json::to_string_pretty(&profile).fixture("serialize profile"),
        )
        .fixture("write profile");

        // a currently wins; preferring b moves b after a.
        let preference = prefer_conflict_copy(&root, "p", "a", "b").fixture("prefer the losing copy");
        assert_eq!(preference, ConflictPreference::Moved, "b changed hands");
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&profile_path).fixture("read profile"))
                .fixture("parse profile");
        let mods = written["mods"].as_array().fixture("mods");
        let a_order = mods
            .iter()
            .find(|entry| entry["id"] == "a")
            .fixture("a entry")["load_order"]
            .as_i64()
            .fixture("a order");
        let b_order = mods
            .iter()
            .find(|entry| entry["id"] == "b")
            .fixture("b entry")["load_order"]
            .as_i64()
            .fixture("b order");
        assert!(b_order > a_order, "b must load after a: {written}");
        let rules = written["load_order_rules"].as_array().fixture("rules");
        assert!(
            rules
                .iter()
                .any(|rule| rule["before"] == "a" && rule["after"] == "b"),
            "the preference is stored as a profile rule: {written}"
        );

        let missing = prefer_conflict_copy(&root, "p", "a", "absent")
            .expect_err("unknown loser refused")
            .to_string();
        assert!(missing.contains("absent"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_pair_is_preferred_whatever_case_its_ids_are_typed_in()
    {
        // Every other command takes `ZZONE` for the mod `zzone`; this one
        // compared ids exactly and refused with "profile has no mod `ZZTWO`".
        // The rule it stores names the profile's own ids, as a solve matches.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prefer-pair-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "bb", "enabled": true, "load_order": 0, "config": "bb.json"},
                {"id": "aa", "enabled": true, "load_order": 1, "config": "aa.json"},
            ]
        });
        let profile_path = profiles.join("p.json");
        fs::write(&profile_path, profile.to_string()).fixture("write profile");

        prefer_conflict_copy(&root, "p", "AA", "BB").fixture("prefer by any spelling");

        let written = load_profile_for_edit(&root, "p").fixture("read profile");
        let order: Vec<&str> = {
            let mut mods: Vec<&ProfileModEntry> = written.mods.iter().collect();
            mods.sort_by_key(|entry| entry.load_order);
            mods.iter().map(|entry| entry.id.as_str()).collect()
        };
        assert_eq!(order, vec!["aa", "bb"], "bb loads after aa");
        let rules: Vec<(&str, &str)> = written
            .load_order_rules
            .iter()
            .map(|rule| (rule.before.as_str(), rule.after.as_str()))
            .collect();
        assert_eq!(rules, vec![("aa", "bb")], "the rule names the profile's ids");
        assert!(
            prefer_conflict_copy(&root, "p", "aa", "AA").is_err(),
            "two spellings of one mod are not a pair"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn byte_identical_copies_are_classified_as_identical()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-same-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).fixture("create fixture");
        fs::create_dir_all(&new_root).fixture("create fixture");
        let contents = "# shared copy\nformat=int16\n[general]\nshared=1\n";
        fs::write(old_root.join("alsoft.ini"), contents).fixture("write fixture");
        fs::write(new_root.join("alsoft.ini"), contents).fixture("write fixture");
        let root_json = || ModInstallRootJson {
            source: ".".to_string(),
            target: ".".to_string(),
            kind: "direct_managed".to_string(),
            enabled: true,
            optional: false,
        };
        let mods = vec![
            IndexedMod {
                id: "old".to_string(),
                skip_files: Vec::new(),
                source_root: old_root,
                roots: vec![root_json()],
            },
            IndexedMod {
                id: "new".to_string(),
                skip_files: Vec::new(),
                source_root: new_root.clone(),
                roots: vec![root_json()],
            },
        ];
        let differences = provider_differences(
            &mods,
            "alsoft.ini",
            &["old".to_string(), "new".to_string()],
            "new",
        );

        assert_eq!(differences.len(), SAMPLE_FILE_COUNT);
        let loser = &differences[1];
        assert_eq!(loser.comparison, "identical");
        assert!(loser.winner_lines.is_empty());
        assert!(loser.loser_lines.is_empty());
        assert!(is_all_copies_identical(&differences));

        // One differing copy makes the target a real line-level conflict.
        fs::write(new_root.join("alsoft.ini"), "# changed\nformat=float32\n").fixture("write");
        let changed = provider_differences(
            &mods,
            "alsoft.ini",
            &["old".to_string(), "new".to_string()],
            "new",
        );
        assert_eq!(changed[1].comparison, "text");
        assert!(!is_all_copies_identical(&changed));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn binary_copies_are_compared_for_identity()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-conflict-binary-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let old_root = root.join("old");
        let new_root = root.join("new");
        fs::create_dir_all(&old_root).expect("create fixture");
        fs::create_dir_all(&new_root).expect("create fixture");
        fs::write(old_root.join("probe.asi"), b"abcdef").expect("write fixture");
        fs::write(new_root.join("probe.asi"), b"abcdef").expect("write fixture");
        fs::write(old_root.join("other.asi"), b"abcdea").expect("write fixture");
        fs::write(new_root.join("other.asi"), b"abcdez").expect("write fixture");
        let root_json = || ModInstallRootJson {
            source: ".".to_string(),
            target: ".".to_string(),
            kind: "direct_managed".to_string(),
            enabled: true,
            optional: false,
        };
        let mods = vec![
            IndexedMod {
                id: "old".to_string(),
                skip_files: Vec::new(),
                source_root: old_root,
                roots: vec![root_json()],
            },
            IndexedMod {
                id: "new".to_string(),
                skip_files: Vec::new(),
                source_root: new_root,
                roots: vec![root_json()],
            },
        ];
        let providers = ["old".to_string(), "new".to_string()];

        let same = provider_differences(&mods, "probe.asi", &providers, "new");
        assert_eq!(same[1].comparison, "identical");
        assert!(is_all_copies_identical(&same));

        let differing = provider_differences(&mods, "other.asi", &providers, "new");
        assert_eq!(differing[1].comparison, "binary");
        assert!(!is_all_copies_identical(&differing));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_lone_reference_is_not_an_identical_conflict()
    {
        let reference = ProviderDifference {
            mod_id: "only".to_string(),
            role: "winner".to_string(),
            source: None,
            comparison: "reference".to_string(),
            winner_lines: Vec::new(),
            loser_lines: Vec::new(),
        };
        assert!(!is_all_copies_identical(&[reference]));
        assert!(!is_all_copies_identical(&[]));
    }

    #[test]
    fn saints_row2_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("SR2_pc.exe"), b"exe").fixture("write fixture");
        let state = state_directory(&root);
        let source_root = state.join("library").join("sr").join("source");
        fs::create_dir_all(source_root.join("mods")).fixture("create fixture");
        fs::write(source_root.join("mods").join("a.xtbl"), b"x").fixture("write fixture");
        fs::create_dir_all(source_root.join("arch")).fixture("create fixture");
        fs::write(source_root.join("arch").join("anims.vpp_pc"), b"vpp")
            .fixture("write fixture");
        fs::write(source_root.join("arch").join("display.ini"), b"[display]")
            .fixture("write fixture");
        fs::create_dir_all(source_root.join("cache")).fixture("create fixture");
        fs::write(source_root.join("cache").join("characters.vpp_pc"), b"vpp")
            .fixture("write fixture");
        let config_dir = state.join("mods").join("sr");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"sr","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"mods","target":"Mods/MyMod","kind":"direct_managed","enabled":true,"optional":false}},{{"source":"arch","target":".","kind":"direct_managed","enabled":true,"optional":false}},{{"source":"cache","target":"cache","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"sr","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_saints_row_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("Juiced")));
        assert!(warnings.iter().any(|line| line.contains(".vpp_pc")));
        // Nested archives (Remastered cache/, SR3 packfiles/) count too.
        assert!(warnings
            .iter()
            .any(|line| line.contains("characters.vpp_pc")));
        assert!(warnings.iter().any(|line| line.contains("display.ini")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The files the fixture writes: folder, name and bytes.
    const SAMPLE_HAZARD_FILES: [(&str, &str, &[u8]); 4] = [
        ("files", "Root.asi", b"asi"),
        ("files", "commandline.txt", b"-novsync"),
        ("script", "My.net.dll", b"dll"),
        ("upd", "update.rpf", b"rpf"),
    ];

    #[test]
    fn gta_v_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("v").join("source");
        for (dir, name, bytes) in SAMPLE_HAZARD_FILES
        {
            fs::create_dir_all(source_root.join(dir)).fixture("create fixture");
            fs::write(source_root.join(dir).join(name), bytes).fixture("write fixture");
        }
        let config_dir = state.join("mods").join("v");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"v","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":".","kind":"direct","enabled":true,"optional":false}},{{"source":"script","target":"scripts","kind":"scripts","enabled":true,"optional":false}},{{"source":"upd","target":"update","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"v","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_gta_v_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("ASI loader")));
        assert!(warnings.iter().any(|line| line.contains("ScriptHookV.dll")));
        assert!(warnings
            .iter()
            .any(|line| line.contains("ScriptHookVDotNet")));
        assert!(warnings.iter().any(|line| line.contains("update.rpf")));
        assert!(warnings.iter().any(|line| line.contains("commandline.txt")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_loader_the_profile_deploys_is_not_reported_missing()
    {
        // The loader checks looked only at the game folder between runs, and
        // a run's files are rolled back afterwards, so a ScriptHook loader
        // imported as a mod was always "missing": a warning enabling the
        // loader mod could never clear.
        let gta_v = loader_profile(
            "v",
            &[("hook", "ScriptHookV.dll", "."), ("hook", "ScriptHookVDotNet.asi", "."), ("script", "My.net.dll", "scripts")],
        );
        let warnings = collect_gta_v_warnings(&gta_v, "p").fixture("warnings");
        assert!(
            !warnings.iter().any(|line| line.contains("ScriptHookV.dll is missing") || line.contains("ScriptHookVDotNet.asi is not")),
            "{warnings:?}"
        );
        fs::remove_dir_all(&gta_v).fixture("remove fixture");

        let gta_iv = loader_profile(
            "iv",
            &[("hook", "ScriptHook.dll", "."), ("plugin", "ScriptHookDotNet.asi", "plugins"), ("script", "My.net.dll", "scripts")],
        );
        let warnings = collect_gta_iv_warnings(&gta_iv, "p").fixture("warnings");
        assert!(
            !warnings.iter().any(|line| line.contains("ScriptHookDotNet.asi is not") || line.contains("ScriptHook.dll is missing")),
            "{warnings:?}"
        );
        fs::remove_dir_all(&gta_iv).fixture("remove fixture");
    }

    const SAMPLE_LOAD_ORDER: i32 = 100;
    /// A profile `p` with one mod `m` whose roots copy each `(folder, file)`
    /// from its library source to the given game target.
    fn loader_profile(name: &str, files: &[(&str, &str, &str)]) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-loader-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("m").join("source");
        let mut roots = Vec::new();
        for (folder, file, target) in files
        {
            fs::create_dir_all(source_root.join(folder)).fixture("create fixture");
            fs::write(source_root.join(folder).join(file), b"x").fixture("write fixture");
            roots.push(serde_json::json!({"source": folder, "target": target, "kind": "direct", "enabled": true, "optional": false}));
        }
        roots.dedup();
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config_path,
            serde_json::json!({"version": 1, "id": "m", "package": "x", "source_root": source_root, "enabled": true, "install_roots": roots}).to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "m", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": config_path}]}).to_string(),
        )
        .fixture("write fixture");
        return root;
    }

    #[test]
    fn gta_iv_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("iv").join("source");
        fs::create_dir_all(source_root.join("files")).fixture("create fixture");
        fs::create_dir_all(source_root.join("plugin")).fixture("create fixture");
        fs::write(source_root.join("plugin").join("My.asi"), b"asi").fixture("write fixture");
        fs::create_dir_all(source_root.join("script")).fixture("create fixture");
        fs::write(source_root.join("script").join("My.net.dll"), b"dll")
            .fixture("write fixture");
        fs::write(
            source_root.join("files").join("commandline.txt"),
            b"-norestrictions",
        )
        .fixture("write fixture");
        fs::write(source_root.join("files").join("GTAIV.exe"), b"exe")
            .fixture("write fixture");
        let config_dir = state.join("mods").join("iv");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"iv","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":".","kind":"direct","enabled":true,"optional":false}},{{"source":"plugin","target":"plugins","kind":"asi","enabled":true,"optional":false}},{{"source":"script","target":"scripts","kind":"scripts","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"iv","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("commandline.txt")));
        assert!(warnings.iter().any(|line| line.contains("GTAIV.exe")));
        assert!(warnings.iter().any(|line| line.contains("ASI loader")));
        assert!(warnings
            .iter()
            .any(|line| line.contains("ScriptHookDotNet")));
        assert!(!warnings
            .iter()
            .any(|line| line.contains("wholesale")));

        // Two proxy loaders can double-load plugins.
        fs::write(root.join("dinput8.dll"), b"dll").fixture("write fixture");
        fs::write(root.join("dsound.dll"), b"dll").fixture("write fixture");
        let duplicated = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(duplicated.iter().any(|line| line.contains("load twice")));

        // An adopted identity root already contains update.rpf; it copies
        // nothing, so it must not raise the wholesale-replacement warning.
        fs::create_dir_all(root.join("update")).fixture("create fixture");
        fs::write(root.join("update").join("update.rpf"), b"rpf").fixture("write fixture");
        let adopted_dir = state.join("mods").join("adopted");
        fs::create_dir_all(&adopted_dir).fixture("create fixture");
        let adopted_config = adopted_dir.join("mod.json");
        fs::write(
            &adopted_config,
            format!(
                r#"{{"version":1,"id":"adopted","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"update","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                root.join("update").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"iv","enabled":true,"load_order":100,"config":"{}"}},{{"id":"adopted","enabled":true,"load_order":110,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\"),
                adopted_config.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let adopted_warnings = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(!adopted_warnings
            .iter()
            .any(|line| line.contains("wholesale")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn update_overlay_shadows_base_paths()
    {
        let targets: BTreeSet<String> = [
            "common/data/x.dat",
            "update/common/data/x.dat",
            "pc/models/y.wdr",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(
            layered_overlay_conflicts(&targets),
            vec!["update/common/data/x.dat".to_string()]
        );
    }

    #[test]
    fn sa_rules_are_not_applied_to_other_adapters()
    {
        let write_profile_fixture = |root: &Path| {
            let profiles = state_directory(root).join("profiles");
            fs::create_dir_all(&profiles).expect("create fixture");
            fs::write(
                profiles.join("p.json"),
                r#"{"version":1,"name":"p","mods":[{"id":"storyline_improvement","enabled":true,"load_order":100,"config":"x"},{"id":"proper_fixes_for_rosa_evolved","enabled":true,"load_order":110,"config":"y"}]}"#,
            )
            .expect("write fixture");
        };

        let iv_root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&iv_root).expect("create fixture");
        fs::write(iv_root.join("GTAIV.exe"), b"exe").expect("write fixture");
        write_profile_fixture(&iv_root);
        assert!(check_profile_compat(&iv_root, "p")
            .expect("check")
            .is_empty());
        fs::remove_dir_all(&iv_root).expect("remove fixture");

        // Without a detected install the historical SA behaviour is unchanged.
        let unknown_root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-unknown-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&unknown_root).expect("create fixture");
        write_profile_fixture(&unknown_root);
        assert!(!check_profile_compat(&unknown_root, "p")
            .expect("check")
            .is_empty());
        fs::remove_dir_all(&unknown_root).expect("remove fixture");
    }

    #[test]
    fn ignore_file_rule_fires_and_fix_writes_profile_list()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-fix-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let rosa_source = state
            .join("library")
            .join("rosa_evolved_june")
            .join("source");
        fs::create_dir_all(&rosa_source).fixture("create fixture");
        fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
                {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
            ]
        });
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string(&profile).fixture("serialize"),
        )
        .fixture("write fixture");

        let findings = check_profile_compat(&root, "p").fixture("check");
        let finding = findings
            .iter()
            .find(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
            .fixture("the file-ignore rule fires");
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "enabled: immersive_weapons_pack-1, rosa_evolved_june"),
            "the finding names the matched mods: {:?}",
            finding.evidence
        );

        let fixed = apply_compat_fixes(&root, "p").fixture("fix");
        assert_eq!(fixed.len(), 1);
        let after = read_profile_json(&profiles.join("p.json")).fixture("read profile");
        let ignored = after
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .fixture("ignore_files array");
        assert!(ignored.iter().any(|value| value.as_str() == Some("weapon.dat")));
        assert!(check_profile_compat(&root, "p")
            .fixture("recheck")
            .iter()
            .all(|finding| finding.rule != "immersive-weapons-rosa-weapon-dat"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_file_the_profile_skips_is_no_conflict()
    {
        // The run never copies a `skip_files` match, but the content index
        // listed it for every mod shipping it: a conflict, and a winner, for
        // a file no run writes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-skip-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, id) in ["early", "late"].into_iter().enumerate()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("handling.cfg"), id).fixture("write fixture");
            fs::write(source.join("payload").join("readme.txt"), id).fixture("write fixture");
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
                "load_order": SAMPLE_LOAD_ORDER * (index as i32 + 1),
                "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({"version": 1, "name": "p", "mods": entries, "skip_files": ["readme.txt"]})
                .to_string(),
        )
        .fixture("write fixture");

        let conflicts = collect_profile_conflicts(&root, "p").fixture("conflicts");

        let targets: Vec<&str> = conflicts.iter().map(|conflict| conflict.target.as_str()).collect();
        assert_eq!(targets, vec!["data/handling.cfg"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_catalog_rule_fires_only_for_the_game_it_is_scoped_to()
    {
        // A rule's `adapter` scoped it nowhere: on San Andreas every rule
        // fired, a GTA IV one included, and on any other game none did, so a
        // user catalog could not warn about GTA IV, V or Saints Row mods.
        let rules: Vec<super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
            {"id": "any", "kind": "warning", "when": ["alpha"], "severity": "warning", "message": "m"},
            {"id": "iv", "kind": "warning", "adapter": "gta-iv", "when": ["alpha"], "severity": "warning", "message": "m"},
            {"id": "v", "kind": "warning", "adapter": "gta-v", "when": ["alpha"], "severity": "warning", "message": "m"}
        ]))
        .fixture("rules");
        let fired = |executable: Option<&str>| {
            let root = env::temp_dir().join(format!(
                "sa-mod-manager-compat-scope-{}-{}-{}",
                executable.unwrap_or("none"),
                std::process::id(),
                unix_now()
            ));
            let profiles = state_directory(&root).join("profiles");
            fs::create_dir_all(&profiles).fixture("create fixture");
            if let Some(executable) = executable
            {
                fs::write(root.join(executable), b"exe").fixture("write fixture");
            }
            fs::write(
                profiles.join("p.json"),
                r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
            )
            .fixture("write fixture");
            let mut ids: Vec<String> = check_profile_compat_with(&root, "p", rules.clone())
                .fixture("check")
                .into_iter()
                .map(|finding| finding.rule)
                .collect();
            ids.sort();
            fs::remove_dir_all(&root).fixture("remove fixture");
            return ids;
        };

        assert_eq!(fired(None), vec!["any"], "San Andreas runs its own catalog");
        assert_eq!(fired(Some("GTAIV.exe")), vec!["iv"]);
    }

    #[test]
    fn an_installed_dependency_satisfies_a_requires_rule_in_any_case()
    {
        // Rule tokens match mod ids without regard to case, but the installed
        // dependency's id was compared exactly: `requires: PedFuncs` reported
        // PedFuncs missing with PedFuncs.asi in the game folder.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-requires-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("PedFuncs.asi"), b"asi").fixture("write fixture");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
        )
        .fixture("write fixture");
        let rules: Vec<super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
            {"id": "needs-pedfuncs", "kind": "requires", "when": ["alpha"], "requires": "PedFuncs", "severity": "warning", "message": "m"}
        ]))
        .fixture("rules");

        let findings = check_profile_compat_with(&root, "p", rules).fixture("check");

        assert!(findings.is_empty(), "{findings:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn only_an_ignore_entry_the_profile_uses_clears_an_ignore_file_rule()
    {
        // Any mention of the file anywhere in modloader.ini (a comment, a
        // longer file name, another profile's IgnoreFiles) counted as ignored,
        // so the finding vanished while ModLoader still loaded both copies.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-ini-ignore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let rosa_source = state.join("library").join("rosa_evolved_june").join("source");
        fs::create_dir_all(&rosa_source).fixture("create fixture");
        fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::to_string(&serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [
                    {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
                    {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
                ]
            }))
            .fixture("serialize"),
        )
        .fixture("write fixture");
        fs::create_dir_all(root.join("modloader")).fixture("create fixture");
        let ini = root.join("modloader").join("modloader.ini");
        let fires = || {
            check_profile_compat(&root, "p")
                .fixture("check")
                .iter()
                .any(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
        };
        let unrelated = "[Folder.Config]\nProfile = Mine\n\n\
                         [Profiles.Mine.Priority]\n; weapon.dat ships twice\n\
                         rosa = 60\n\n[Profiles.Mine.IgnoreFiles]\nold_weapon.dat\n\n\
                         [Profiles.Other.IgnoreFiles]\nweapon.dat\n";
        fs::write(&ini, unrelated).fixture("write ini");
        assert!(fires(), "no entry the profile uses ignores weapon.dat");

        // The managed profile inherits the active one; a glob counts too.
        fs::write(&ini, format!("{unrelated}\n[Profiles.Mine.IgnoreFiles]\nWEAPON.DAT\n"))
            .fixture("write ini");
        assert!(!fires(), "the inherited active profile ignores it");
        fs::write(&ini, format!("{unrelated}\n[Profiles.SAMM_p.IgnoreFiles]\n*.dat\n"))
            .fixture("write ini");
        assert!(!fires(), "the managed profile's glob ignores it");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_rule_is_about_distinct_mods_and_unless_means_another_mod()
    {
        // `when: [A, B]` was satisfied by one mod matching both tokens, and
        // the mods a rule is about counted toward its `unless`. The bundled
        // `proper-fixes-rosa-without-rosa` (unless `rosa_evolved`) could then
        // never fire, since the Proper Fixes variant's own id contains it, and
        // `priority-proper-fixes-above-rosa` matched Proper Fixes alone.
        let rule = |when: &[&str], unless: &[&str]| -> super::super::rules::CompatRule {
            return serde_json::from_value(serde_json::json!({
                "id": "t", "kind": "warning", "when": when, "unless": unless,
                "severity": "warning", "message": "m"
            }))
            .fixture("rule");
        };
        let ids = |values: &[&str]| -> BTreeSet<String> {
            return values.iter().map(|value| value.to_string()).collect();
        };
        let without_rosa = rule(&["proper_fixes_for_rosa_evolved"], &["rosa_evolved"]);
        assert!(
            is_rule_match(&without_rosa, &ids(&["proper_fixes_for_rosa_evolved"])),
            "the variant alone fires: its own id does not count as RoSA"
        );
        assert!(
            !is_rule_match(
                &without_rosa,
                &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
            ),
            "another mod matching `unless` suppresses it"
        );
        let pair = rule(&["proper_fixes_for_rosa_evolved", "rosa_evolved"], &[]);
        assert!(
            !is_rule_match(&pair, &ids(&["proper_fixes_for_rosa_evolved"])),
            "one mod is not the pair the rule is about"
        );
        assert!(is_rule_match(
            &pair,
            &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
        ));
    }

    #[test]
    fn exact_rule_tokens_distinguish_a_mod_from_its_variant()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let write_profile = |ids: &[&str]| {
            let mods: Vec<serde_json::Value> = ids
                .iter()
                .map(|id| {
                    serde_json::json!({
                        "id": id,
                        "enabled": true,
                        "load_order": SAMPLE_LOAD_ORDER,
                        "config": format!("{id}/mod.json"),
                    })
                })
                .collect();
            let profile = serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": mods
            });
            fs::write(
                profiles.join("p.json"),
                serde_json::to_string(&profile).fixture("serialize"),
            )
            .fixture("write fixture");
        };
        let rule = |ids: &[&str]| -> bool {
            write_profile(ids);
            check_profile_compat(&root, "p")
                .fixture("check")
                .iter()
                .any(|finding| finding.rule == "proper-fixes-standard-and-rosa-variant")
        };

        assert!(
            rule(&["proper_fixes", "proper_fixes_for_rosa_evolved"]),
            "both variants are redundant"
        );
        assert!(!rule(&["proper_fixes"]), "the standard pack alone is fine");
        assert!(
            !rule(&["proper_fixes_for_rosa_evolved"]),
            "the RoSA variant alone must not satisfy the `=proper_fixes` token"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_rule_requiring_an_exact_dependency_id_finds_it_installed()
    {
        // `=` marks a required id as exact. Preflight strips it before
        // looking the id up in the dependency catalog; a compatibility rule
        // did not, so `requires: "=pedfuncs"` reported PedFuncs missing with
        // PedFuncs.asi installed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-requires-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("PedFuncs.asi"), b"asi").fixture("install PedFuncs");
        let rule: super::super::rules::CompatRule = serde_json::from_value(serde_json::json!({
            "id": "needs-pedfuncs",
            "kind": "requires",
            "requires": "=pedfuncs",
            "severity": "error",
            "message": "needs PedFuncs",
        }))
        .fixture("rule");

        let finding = requires_finding(&root, &rule, &BTreeSet::new());

        assert!(finding.is_none(), "PedFuncs is installed: {finding:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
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

fn profile_ids(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    // The mods a run deploys; an unreadable mod.json is kept (preflight
    // reports it separately), one the run skips is not.
    return Ok(profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| crate::planning::is_mod_config_deployable(&config))
                .unwrap_or(true)
        })
        .map(|entry| entry.id.clone())
        .collect());
}

/// Every game-relative path a run of the profile deploys, lowercased, for a
/// check that asks whether the run itself puts a file in place.
pub(crate) fn profile_run_targets(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    return Ok(index.entries.iter().map(|entry| entry.target.to_ascii_lowercase()).collect());
}

fn indexed_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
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
        // A mod the run skips copies nothing: it is no provider and no winner.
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

fn modloader_folder_for_target(target: &str) -> Option<String>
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

#[cfg(test)]
mod patch_template_tests
{
    use super::*;

    #[test]
    fn patch_template_keeps_the_losing_providers_values()
    {
        let differences = vec![
            ProviderDifference {
                mod_id: "winner".to_string(),
                role: "winner".to_string(),
                source: None,
                comparison: "text".to_string(),
                winner_lines: Vec::new(),
                loser_lines: Vec::new(),
            },
            ProviderDifference {
                mod_id: "loser".to_string(),
                role: "loser".to_string(),
                source: None,
                comparison: "text".to_string(),
                winner_lines: vec![
                    LineAt {
                        line: SAMPLE_FIRST_MATCHING_LINE,
                        text: "APC 13000 4.5".to_string(),
                        section: None,
                        ambiguous_key: false,
                    },
                    LineAt {
                        line: SAMPLE_NEXT_MATCHING_LINE,
                        text: "Volume=0.5".to_string(),
                        section: Some("Handling".to_string()),
                        ambiguous_key: false,
                    },
                ],
                loser_lines: vec![
                    LineAt {
                        line: SAMPLE_FIRST_MATCHING_LINE,
                        text: "APC 13000 2.5".to_string(),
                        section: None,
                        ambiguous_key: false,
                    },
                    LineAt {
                        line: SAMPLE_NEXT_MATCHING_LINE,
                        text: "Volume=0.8".to_string(),
                        section: Some("Handling".to_string()),
                        ambiguous_key: false,
                    },
                ],
            },
        ];
        let document = patch_template_for_target("data/x.dat", &differences);
        let operations = document["patches"]["data/x.dat"]
            .as_array()
            .fixture("operations array");
        assert_eq!(operations.len(), SAMPLE_FILE_COUNT);
        assert!(operations.iter().any(|operation| {
            operation["key"] == "APC" && operation["value"] == "13000 2.5"
        }));
        assert!(operations.iter().any(|operation| {
            operation["key"] == "Volume" && operation["value"] == "0.8"
        }));
        assert!(
            operations.iter().any(|operation| {
                operation["key"] == "Volume" && operation["section"] == "Handling"
            }),
            "a sectioned setting keeps its section so the patch cannot rewrite every copy: {operations:?}"
        );
        assert!(operations
            .iter()
            .all(|operation| operation["op"] == "set-key"));
    }
}

#[cfg(test)]
mod losing_difference_tests
{
    use super::*;

    fn difference_text(mod_id: &str, role: &str) -> ProviderDifference
    {
        return ProviderDifference {
            mod_id: mod_id.to_string(),
            role: role.to_string(),
            source: None,
            comparison: "text".to_string(),
            winner_lines: Vec::new(),
            loser_lines: Vec::new(),
        };
    }

    #[test]
    fn losing_differences_are_the_requested_mods_loser_entries()
    {
        let explanation = Explanation {
            query: "settings.ini".to_string(),
            profile: "p".to_string(),
            external_matches: Vec::new(),
            cross_kind: Vec::new(),
            bootstrap_matches: Vec::new(),
            modloader_conflicts: Vec::new(),
            modloader_ignored: Vec::new(),
            matches: vec![ExplainedTarget {
                target: "modloader/shared/settings.ini".to_string(),
                category: "Config".to_string(),
                providers: Vec::new(),
                winner: "b".to_string(),
                winner_override: None,
                protected: None,
                documentation: false,
                mergeable: false,
                differences: vec![
                    difference_text("b", "winner"),
                    difference_text("a", "loser"),
                    difference_text("c", "loser"),
                ],
            }],
        };
        let differences = losing_differences_for_mod(
            &explanation,
            "a",
            "MODLOADER/SHARED/SETTINGS.INI",
        );
        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].mod_id, "a");
        let winner_differences =
            losing_differences_for_mod(&explanation, "b", "modloader/shared/settings.ini");
        assert!(winner_differences.is_empty(), "the winner is not a loser");
    }
}

#[cfg(test)]
mod single_value_patch_tests
{
    use super::*;

    #[test]
    fn a_single_value_patch_is_a_valid_set_key_document()
    {
        let document = single_value_patch_document(
            "modloader/shared/settings.ini",
            "quality",
            "2",
            Some("GENERAL"),
        );
        let extra: BTreeMap<String, serde_json::Value> = document
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let patches = parse_profile_patches(&extra).fixture("parses as profile patches");
        assert!(patches.contains_key("modloader/shared/settings.ini"));
        let operation = &document["patches"]["modloader/shared/settings.ini"][0];
        assert_eq!(operation["op"], "set-key");
        assert_eq!(operation["key"], "quality");
        assert_eq!(operation["value"], "2");
        assert_eq!(
            operation["section"], "GENERAL",
            "a sectioned line keeps its section in the patch"
        );
    }
}

#[cfg(test)]
mod manual_step_collision_tests
{
    use super::*;

    fn payload_shape(path: &str, tool: &str) -> ManualPayload
    {
        return ManualPayload {
            path: path.to_string(),
            tool: tool.to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
    }

    #[test]
    fn shared_external_tool_paths_collide_after_normalization()
    {
        let first = vec![payload_shape("Update\\Update.rpf/common/data/x.ymt", "OpenIV")];
        let second = vec![payload_shape("update/update.rpf/common/data/x.ymt", "OpenIV")];
        let mods = vec![
            ("beta".to_string(), second.as_slice()),
            ("alpha".to_string(), first.as_slice()),
        ];
        let collisions = manual_step_collisions_from(&mods);
        assert_eq!(collisions.len(), 1);
        assert_eq!(
            collisions[0].path.to_ascii_lowercase(),
            "update/update.rpf/common/data/x.ymt"
        );
        assert_eq!(
            collisions[0].providers,
            vec!["alpha".to_string(), "beta".to_string()]
        );
    }

    #[test]
    fn uninstall_and_save_steps_never_collide()
    {
        let first = vec![
            payload_shape("Uninstaller.oiv", "uninstall"),
            payload_shape("save.ini", "game saves"),
            payload_shape("same.dll", "manual placement"),
        ];
        let second = vec![
            payload_shape("Uninstaller.oiv", "uninstall"),
            payload_shape("save.ini", "game saves"),
        ];
        let mods = vec![
            ("alpha".to_string(), first.as_slice()),
            ("beta".to_string(), second.as_slice()),
        ];
        assert!(
            manual_step_collisions_from(&mods).is_empty(),
            "removal and save steps are alternatives, not shared targets"
        );
    }
}

#[cfg(test)]
mod manual_step_target_tests
{
    use super::*;

    #[test]
    fn shared_install_targets_are_reported_once_per_mod()
    {
        let per_mod = vec![
            (
                "alpha".to_string(),
                vec![
                    "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                    "Update/Update.rpf::common/data/ai/weapons.meta".to_string(),
                ],
            ),
            (
                "beta".to_string(),
                vec![
                    "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                    "common.rpf::data/pedhealth.meta".to_string(),
                ],
            ),
        ];
        let shared = manual_step_targets_from(&per_mod, SingleProviderFilter::SharedOnly);
        assert_eq!(shared.len(), 1);
        let everything = manual_step_targets_from(&per_mod, SingleProviderFilter::Include);
        assert_eq!(everything.len(), SAMPLE_FILE_COUNT);
        assert_eq!(shared.len(), 1);
        assert_eq!(
            shared[0].providers,
            vec!["alpha".to_string(), "beta".to_string()]
        );
        assert!(shared[0]
            .target
            .to_ascii_lowercase()
            .starts_with("update/update.rpf::"));
    }


    #[test]
    fn step_suggestions_pick_the_load_order_latest_provider()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-step-suggest-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let mut configs = Vec::new();
        for (id, model) in step_suggestions_pick_the_load_order_latest_provider_cases()
        {
            let source = root.join("sources").join(id);
            let package = source.join("pkg.oiv");
            fs::create_dir_all(&package).fixture("create fixture");
            let assembly = format!(
                "<package><content><archive path=\"update/update.rpf\"><add source=\"{model}\">common/data/shared.meta</add></archive></content></package>"
            );
            fs::write(package.join("assembly.xml"), assembly).fixture("write fixture");
            let config = state_directory(&root)
                .join("mods")
                .join(id)
                .join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create mod dir");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": package.display().to_string(),
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "install_roots": [],
                    "manual_payloads": [{
                        "path": "pkg.oiv",
                        "tool": "OpenIV",
                        "reason": "OpenIV package",
                    }]
                })
                .to_string(),
            )
            .fixture("write fixture");
            configs.push(config);
        }
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "alpha", "enabled": true, "load_order": SAMPLE_FIRST_LOAD_ORDER, "config": configs[0].display().to_string()},
                {"id": "beta", "enabled": true, "load_order": SAMPLE_NEXT_LOAD_ORDER, "config": configs[1].display().to_string()},
            ]
        });
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string_pretty(&profile).fixture("serialize profile"),
        )
        .fixture("write fixture");

        let report = suggest_step_choices(&root, "p").fixture("suggest");
        assert_eq!(report.shared, 1);
        assert_eq!(report.undecided, 1);
        assert_eq!(report.suggestions[0].suggested, "beta");

        let recorded =
            apply_step_suggestions(&root, "p", &report.suggestions).fixture("apply suggestions");
        assert_eq!(recorded, 1);
        let after = suggest_step_choices(&root, "p").fixture("suggest again");
        assert_eq!(after.undecided, 0);
        let decided = collect_manual_step_targets(&root, "p").fixture("read targets");
        assert_eq!(decided.targets[0].chosen.as_deref(), Some("beta"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `step_suggestions_pick_the_load_order_latest_provider`, declared apart from the logic that reads them.
    fn step_suggestions_pick_the_load_order_latest_provider_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("alpha", "alpha.meta"), ("beta", "beta.meta")];
    }
    #[test]
    fn stale_step_choices_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-stale-choices-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        let mut choices = serde_json::Map::new();
        choices.insert(
            "update/update.rpf::gone.meta".to_string(),
            serde_json::Value::String("alpha".to_string()),
        );
        profile.extra.insert(
            "step_choices".to_string(),
            serde_json::Value::Object(choices),
        );
        write_profile_json(&root, &profile).fixture("write fixture");
        let problems = stale_step_choices(&root, "p").fixture("check choices");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("names no shared external-tool target"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recorded_choices_attach_case_insensitively()
    {
        let mut targets = vec![ManualStepTarget {
            target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
            providers: vec!["alpha".to_string(), "beta".to_string()],
            chosen: None,
        }];
        let mut choices = BTreeMap::new();
        choices.insert(
            "UPDATE/UPDATE.RPF::COMMON/DATA/AI/WEAPONS.META".to_string(),
            "beta".to_string(),
        );
        apply_step_choices(&mut targets, &choices);
        assert_eq!(targets[0].chosen.as_deref(), Some("beta"));
    }
}

#[cfg(test)]
mod asset_conflict_tests
{
    use super::*;

    #[test]
    fn conflicts_group_by_adapter_asset_family()
    {
        let conflicts = vec![
            conflict_report("models/car.txd"),
            conflict_report("models/car.dff"),
            conflict_report("data/handling.cfg"),
        ];
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-asset-families-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let adapter = discover_install_at(&root).map(|install| install.adapter);
        let groups = group_conflicts_by_asset_family(adapter, &conflicts);
        assert_eq!(groups.get("texture").map(Vec::len), Some(1));
        assert_eq!(groups.get("model").map(Vec::len), Some(1));
        assert!(!groups.contains_key("config"));
        assert!(
            group_conflicts_by_asset_family(None, &conflicts).is_empty(),
            "an unknown adapter declares no asset families"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn conflict_report(target: &str) -> ProfileConflict
    {
        return ProfileConflict {
            target: target.to_string(),
            providers: vec!["a".to_string(), "b".to_string()],
            winner: "b".to_string(),
            winner_override: None,
            protected: None,
            documentation: false,
            mergeable: false,
        };
    }
}

#[cfg(test)]
mod shadowed_mod_tests
{
    use super::*;

    #[test]
    fn only_a_mod_that_wins_none_of_its_copyable_targets_is_shadowed()
    {
        let entries = [
            fixture_entry("a.dat", &["old", "new"]),
            fixture_entry("b.dat", &["old", "new"]),
            fixture_entry("unique.dat", &["partial", "new"]),
            fixture_entry("solo.dat", &["partial"]),
            fixture_entry("readme.txt", &["old", "new"]),
        ];
        let shadowed = shadowed_mods(&entries, &BTreeMap::new(), None);
        assert_eq!(shadowed.len(), 1, "only `old` wins nothing: {shadowed:?}");
        assert_eq!(shadowed[0].mod_id, "old");
        assert_eq!(shadowed[0].provided, SAMPLE_FILE_COUNT, "documentation does not count");
        assert_eq!(shadowed[0].winner, "new");
        assert_eq!(shadowed[0].won_by_winner, SAMPLE_FILE_COUNT);
    }

    #[test]
    fn a_mod_with_an_undecided_claim_is_not_called_shadowed()
    {
        let entries = [fixture_entry("a.dat", &["old", "new"])];
        let mut winners = BTreeMap::new();
        winners.insert("a.dat".to_string(), "old".to_string());
        winners.insert("*.dat".to_string(), "new".to_string());
        assert!(
            shadowed_mods(&entries, &winners, None).is_empty(),
            "conflicting winner claims are a different problem, not shadowing"
        );
    }

    fn fixture_entry(target: &str, providers: &[&str]) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::Data,
            providers: providers.iter().map(|id| id.to_string()).collect(),
            claims: Vec::new(),
        };
    }
}
#[cfg(test)]
mod explain_spelling_tests
{
    use super::*;
    use crate::prelude::FixtureValue;


    #[test]
    fn a_target_typed_from_the_game_folder_is_explained()
    {
        // In a shell at the game folder, tab completion types `.\shared.asi`.
        // `explain shared.asi` named its providers and winner, but the same
        // file typed with `./` or `.\` matched nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-explain-spelling-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&root).fixture("create state");
        let source = root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create payload");
        fs::write(source.join("payload").join("shared.asi"), b"asi").fixture("write payload");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "payload", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");

        for query in a_target_typed_from_the_game_folder_is_explained_cases()
        {
            let explanation = explain_target_with_diff(&root, "default", query, DifferenceDetail::Omit)
                .fixture("explain");
            assert_eq!(explanation.matches.len(), 1, "{query} names the deployed file");
            assert_eq!(explanation.matches[0].winner, "m", "{query}");
        }
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_target_typed_from_the_game_folder_is_explained`, declared apart from the logic that reads them.
    fn a_target_typed_from_the_game_folder_is_explained_cases() -> Vec<&'static str>
    {
        return vec!["shared.asi", "./shared.asi", ".\\shared.asi", "./SHARED.ASI"];
    }
    #[test]
    fn a_modloader_priority_is_explained_as_the_run_writes_it()
    {
        // A run renders the profile's ModLoader section, with each folder's
        // priority (its override, or its rank in the load order). Explain read
        // the game's modloader.ini instead, which holds that section only once
        // a run of this profile wrote it: before the first run, or after a
        // cleanup, it showed no priority while the run wrote one.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-explain-priority-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&root).fixture("create state");
        let source = root.join("sources").join("pack");
        fs::create_dir_all(source.join("payload")).fixture("create payload");
        fs::write(source.join("payload").join("car.dff"), b"dff").fixture("write payload");
        let config = state_directory(&root).join("mods").join("pack").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": "pack",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "payload", "target": "modloader/pack", "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");
        let state = state_directory(&root);
        let mut overrides = super::super::modloader_priority::read_modloader_overrides(&state, "default");
        super::super::modloader_priority::set_folder_priority(&mut overrides, "pack", Some(PINNED_PRIORITY));
        super::super::modloader_priority::write_modloader_overrides(&state, "default", &overrides)
            .fixture("pin the folder's priority");

        let explanation = explain_target_with_diff(&root, "default", "car.dff", DifferenceDetail::Omit)
            .fixture("explain");

        assert_eq!(explanation.matches.len(), 1);
        assert_eq!(explanation.matches[0].providers[0].modloader_priority, Some(PINNED_PRIORITY));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The priority the test pins for its folder.
    const PINNED_PRIORITY: i32 = 77;
}
#[cfg(test)]
mod priority_fix_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    /// The bundled rule that orders Proper Fixes above RoSA Evolved.
    const PROPER_FIXES_RULE: &str = "priority-proper-fixes-above-rosa";
    /// Priorities the user pinned the other way round.
    const PINNED_LOW: i32 = 10;
    const PINNED_HIGH: i32 = 90;


    #[test]
    fn a_priority_fix_moves_the_folders_the_rule_found()
    {
        // A `priority_above` rule finds its folders by a fragment of their
        // name (`proper fixes`). Its fix pinned priorities under the fragment
        // itself, which names no folder, so a run never applied them:
        // `doctor --fix` reported the order fixed and nothing changed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-priority-fix-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&root).fixture("create state");
        for (id, folder) in a_priority_fix_moves_the_folders_the_rule_found_cases()
        {
            let source = root.join("sources").join(id);
            fs::create_dir_all(&source).fixture("create source");
            fs::write(source.join("fix.dff"), b"dff").fixture("write payload");
            let config = state_directory(&root).join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
            let mod_json = serde_json::json!({
                "version": 1,
                "id": id,
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{folder}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, mod_json.to_string()).fixture("write mod.json");
            add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");
        }
        // The run orders the pair by the rule; priorities pinned by hand win.
        let state = state_directory(&root);
        let mut overrides = super::super::modloader_priority::read_modloader_overrides(&state, "default");
        super::super::modloader_priority::set_folder_priority(&mut overrides, "1 Proper Fixes", Some(PINNED_LOW));
        super::super::modloader_priority::set_folder_priority(&mut overrides, "RoSA Project Evolved v2", Some(PINNED_HIGH));
        super::super::modloader_priority::write_modloader_overrides(&state, "default", &overrides)
            .fixture("pin the priorities");
        let is_violated = || {
            return check_profile_compat(&root, "default")
                .fixture("check the profile")
                .iter()
                .any(|finding| finding.rule == PROPER_FIXES_RULE);
        };
        assert!(is_violated(), "RoSA starts above Proper Fixes");

        apply_compat_fixes(&root, "default").fixture("apply the fixes");

        assert!(!is_violated(), "the fix puts Proper Fixes above RoSA");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_priority_fix_moves_the_folders_the_rule_found`, declared apart from the logic that reads them.
    fn a_priority_fix_moves_the_folders_the_rule_found_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("proper_fixes_for_rosa_evolved", "1 Proper Fixes"), ("rosa_evolved", "RoSA Project Evolved v2")];
    }
}
/// What preferring a conflict pair's losing copy changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictPreference
{
    /// The loser now loads right after the winner, so its copies win.
    Moved,
    /// The loser already loaded after the winner: its copies already won.
    AlreadyLoadsAfter,
}

/// Move `loser` immediately after `winner` in the profile's load order, so the
/// loser's copies win the files the pair shares (profile `winners` overrides
/// still take precedence). The explicit human action behind a conflict pair;
/// every other mod keeps its relative position. Reports whether `loser`
/// already loaded after `winner`: the pair given the other way round, which
/// changes no winner.
pub(crate) fn prefer_conflict_copy(
    game_root: &Path,
    profile_name: &str,
    winner: &str,
    loser: &str,
) -> Result<ConflictPreference, AppError>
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
    let already_after = ids.iter().position(|id| *id == winner).is_some_and(|index| index < loser_index);
    let moved = ids.remove(loser_index);
    let Some(winner_index) = ids.iter().position(|id| *id == winner)
    else
    {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{winner}`"
        )));
    };
    ids.insert(winner_index.saturating_add(1), moved);
    // Record the choice as a profile rule so a later solve cannot split the
    // pair the user just decided. It goes first: a rule refused for closing
    // an ordering cycle leaves the order as it was.
    super::profile_rules::update_profile_order_rules(
        game_root,
        profile_name,
        RuleClear::Keep,
        &[(winner, loser)],
    )?;
    set_profile_mod_order_list(game_root, profile_name, &ids)?;
    let preference = if already_after { ConflictPreference::AlreadyLoadsAfter } else { ConflictPreference::Moved };
    return Ok(preference);
}
