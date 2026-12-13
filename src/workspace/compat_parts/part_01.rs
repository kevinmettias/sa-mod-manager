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
