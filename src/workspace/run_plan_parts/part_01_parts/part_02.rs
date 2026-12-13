fn collect_run_plan_with_options(
    game_root: &Path,
    profile_name: &str,
    detail: PlanDetail,
) -> Result<RunPlan, AppError>
{
    let check_identical = detail.check_identical;
    let include_runtime = detail.include_runtime;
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
    let skip_files: Vec<String> = profile
        .extra
        .get("skip_files")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let winners: BTreeMap<String, String> = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(pattern, winner)| {
                    winner
                        .as_str()
                        .map(|winner| (pattern.clone(), winner.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    // The preview decides winners exactly as the run does.
    let winner_provides = crate::planning::winner_provided_destinations(
        &profile.mods,
        game_root,
        &winners,
        &skip_files,
    );
    let mut plan = RunPlan {
        profile: profile_name.to_string(),
        roots: Vec::new(),
        files: RunPlanFileCounts::default(),
        total_bytes: 0,
        overwrites: Vec::new(),
        missing_sources: Vec::new(),
        option_choices: BTreeMap::new(),
        placements: Vec::new(),
        in_place: Vec::new(),
    };
    let mut destinations: BTreeMap<String, String> = BTreeMap::new();
    for entry in profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            plan.missing_sources.push(format!("{} (config)", entry.id));
            continue;
        };
        // A mod disabled in its own mod.json deploys nothing on a run (see
        // mod_config_deploys); one awaiting review is counted below.
        if !config.enabled
        {
            continue;
        }
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        if !config.available_options.is_empty()
        {
            plan.option_choices
                .insert(entry.id.clone(), config.available_options.clone());
        }
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if !root.enabled
            {
                continue;
            }
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(path_from_package_root(&root.source)?)
            };
            let source_exists = source.exists();
            let single_file = source.is_file();
            let target_relative = path_from_package_root(&root.target)?;
            let target_root = game_root.join(&target_relative);
            let mut planned_files =
                source_files_for_preview(&source, &entry.id, &mut plan);
            // Mirror what a run actually does with this root: a needs-review
            // package and a bootstrap root are never materialized, so their
            // files are previewed separately, not as planned copies.
            if config.review.as_deref() == Some("needs-review")
            {
                plan.files.review_blocked += planned_files.len();
                planned_files.clear();
            }
            else if root.kind.eq_ignore_ascii_case("bootstrap") && !include_runtime
            {
                plan.files.runtime += planned_files.len();
                planned_files.clear();
            }
            else
            {
                let policy = CopyPolicy {
                    skip: &skip_files,
                    winners: optional_winners(&winners),
                    winner_provides: Some(&winner_provides),
                    mod_id: &entry.id,
                };
                let check = RunFileCheck {
                    policy: &policy,
                    game_root,
                    source: &source,
                    target_relative: &target_relative,
                    single_file,
                    include_runtime,
                };
                planned_files.retain(|file| {
                    let RunFileRoute { decision, destination } =
                        run_file_decision(&check, file);
                    match decision
                    {
                        RunFileDecision::Copy => return true,
                        RunFileDecision::Runtime => plan.files.runtime += 1,
                        RunFileDecision::Save => plan.files.save += 1,
                        RunFileDecision::ManagerState => plan.files.manager_state += 1,
                        RunFileDecision::InPlace => {
                            plan.files.already_present += 1;
                            plan.in_place.push(destination);
                        }
                        RunFileDecision::Skipped => plan.files.skipped += 1,
                        RunFileDecision::Suppressed => plan.files.suppressed += 1,
                    }
                    return false;
                });
            }
            planned_files = classify_plan_destinations(
                &mut plan,
                planned_files,
                PlanDestinationCheck {
                    source: &source,
                    target_root: &target_root,
                    game_root,
                    single_file,
                    check_identical,
                },
            );
            let bytes: u64 = planned_files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum();
            let file_count = planned_files.len();
            plan.files.total += file_count;
            plan.total_bytes += bytes;
            // Track which root claims each destination for overwrite detection.
            if source_exists
            {
                record_plan_placements(
                    &mut plan,
                    &planned_files,
                    PlacementScope {
                        source: &source,
                        target_root: &target_root,
                        single_file,
                        mod_id: &entry.id,
                    },
                    &mut destinations,
                );
            }
            plan.roots.push(RunPlanRoot {
                mod_id: entry.id.clone(),
                load_order: entry.load_order,
                source: root.source.clone(),
                target: root.target.clone(),
                kind: root.kind.clone(),
                files: file_count,
                bytes,
                source_exists,
            });
        }
    }
    plan.overwrites.sort();
    return Ok(plan);
}

/// The winners map when it has any entries.
fn optional_winners(
    winners: &BTreeMap<String, String>,
) -> Option<&BTreeMap<String, String>>
{
    if winners.is_empty()
    {
        return None;
    }
    return Some(winners);
}

/// Where one root's files land, plus whether the preview should hash them.
#[derive(Clone, Copy)]
struct PlanDestinationCheck<'a>
{
    source: &'a Path,
    target_root: &'a Path,
    game_root: &'a Path,
    single_file: bool,
    check_identical: bool,
}
