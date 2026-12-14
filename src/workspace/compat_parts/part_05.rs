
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
