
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
