
/// Same preflight, optionally verifying each library's SHA-256 tree against its
/// import manifest. Metadata drift (file count/bytes) is always checked.
pub(crate) fn preflight_profile_verified(
    game_root: &Path,
    profile_name: &str,
    force: ForceMode,
    depth: HashDepth,
) -> Result<PreflightOutcome, AppError>
{
    let force = force.is_forced();
    let verify_tree = depth.is_full();
    let mut outcome = PreflightOutcome::default();
    // Detect the installed version once and evaluate every enabled mod against
    // its declared compatibility. A game update is surfaced even when no mod
    // declares a range, because older mods often break silently.
    let game_version = super::game_compat::refresh_game_version(game_root).ok();
    if let Some(refresh) = &game_version
        && refresh.changed
    {
        outcome.warnings.push(format!(
            "game updated from {} to {}; re-check mod compatibility",
            refresh
                .previous_display
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            refresh.info.display
        ));
    }
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    // The mods a run actually deploys: profile-enabled with a readable mod.json
    // that is itself enabled and not needs-review. A mod the run skips must
    // not satisfy another's requirement or count as a conflict.
    let enabled_ids: BTreeSet<String> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| crate::planning::is_mod_config_deployable(&config))
                .unwrap_or(false)
        })
        .map(|entry| entry.id.clone())
        .collect();
    // A winner override suppresses every other mod's copy of the destination. If
    // the named mod is missing or disabled, no copy happens at all and the file
    // is silently left stale or absent — block until the profile is corrected.
    if let Some(winners) = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
    {
        let known_disabled = |winner: &str| {
            profile
                .mods
                .iter()
                .any(|entry| entry.id.eq_ignore_ascii_case(winner))
        };
        for (pattern, winner) in winners
        {
            let Some(winner) = winner.as_str() else {
                continue;
            };
            if enabled_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(winner))
            {
                continue;
            }
            let reason = if known_disabled(winner)
            {
                "is disabled in this profile"
            }
            else
            {
                "is not in this profile"
            };
            // A run lets a claim decide only among a file's providers, so this
            // rule decides nothing and its files go by load order: worth a
            // warning (likely a typo or a stale rule), not a blocked run.
            outcome.warnings.push(format!(
                "winner `{pattern}` names `{winner}`, which {reason}; the rule decides nothing and its files go by load order"
            ));
        }
        // Index-based check: two patterns naming different providers of one
        // target suppress each other, leaving it uncopied. Tolerate an
        // unreadable config here the same way the loop below does.
        match super::compat::winner_override_problems(game_root, profile_name)
        {
            Ok(problems) => outcome.blockers.extend(problems),
            Err(err) => outcome.warnings.push(format!(
                "winner overrides could not be checked against profile content: {err}"
            )),
        }
        // Rules naming a present mod that lacks their files decide nothing.
        if let Ok(idle) = super::compat::idle_winner_rules(game_root, profile_name)
        {
            outcome.warnings.extend(idle);
        }
    }
    let dependencies = super::dependencies::collect_dependency_status(game_root);

    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            // Materialization would abort on this mod and roll everything back;
            // fail before any copying instead.
            outcome.blockers.push(format!(
                "{} has no readable mod.json ({}); re-import it or disable it in this profile",
                entry.id,
                entry.config.display()
            ));
            continue;
        };
        // The run skips a mod disabled in its own mod.json; nothing else about
        // it affects the run.
        if !config.enabled
        {
            outcome.warnings.push(format!(
                "{} is enabled in this profile but disabled in its mod.json; this run skips it",
                config.id
            ));
            continue;
        }
        if let Some(refresh) = &game_version
        {
            let evaluation =
                super::game_compat::evaluate_mod_game_compat(&config, &refresh.info);
            push_version_finding(
                &mut outcome,
                &config.id,
                &refresh.info.display,
                &evaluation,
            );
        }
        // A profile setting for a root the mod no longer has (renamed or
        // dropped by an update) applies to nothing: a root it disabled or
        // retargeted now deploys as the mod ships it.
        for key in entry.root_overrides.keys()
        {
            if !config
                .install_roots
                .iter()
                .any(|root| crate::reporting::is_same_game_path(&root.source, key))
            {
                outcome.warnings.push(format!(
                    "{}: this profile's setting for install root `{key}` matches no root of the mod (renamed or removed by an update?), so the mod's roots deploy as it ships them; review them in this profile",
                    config.id
                ));
            }
        }
        let mut review_blocked = false;
        if let Some(shape) = config.shape.as_deref()
            && has_review_requirement(shape)
            && config.review.as_deref() != Some("approved")
        {
            outcome.blockers.push(format!(
                "{} is a {} package awaiting review; approve it with `review <id> approved` after checking its install roots",
                config.id, shape
            ));
            review_blocked = true;
        }
        let needs_review = config.review.as_deref() == Some("needs-review");
        if !review_blocked && needs_review
        {
            outcome.blockers.push(format!(
                "{} is marked needs-review in mod.json",
                config.id
            ));
        }
        // Even forced, a run skips a needs-review mod: its own requirements,
        // conflicts and library drift do not affect this run.
        if needs_review
        {
            continue;
        }
        if let Some(drift) = super::integrity::verify_library(
            game_root,
            &config,
            if verify_tree
            {
                HashDepth::Full
            }
            else
            {
                HashDepth::Quick
            },
        )?
            && drift.is_drifted()
        {
            outcome.blockers.push(format!(
                "{}; re-import the package (or restore from trash) before running",
                drift.summary()
            ));
        }
        for required in &config.requires
        {
            let satisfied_by_mod = is_another_enabled_mod_match(&enabled_ids, &config.id, required);
            let dependency_id = required.trim().trim_start_matches('=').trim();
            let satisfied_by_dependency = dependencies
                .iter()
                .any(|status| status.found && status.id.eq_ignore_ascii_case(dependency_id));
            if !satisfied_by_mod && !satisfied_by_dependency
            {
                outcome.blockers.push(format!(
                    "{} requires `{required}`, which is neither enabled nor detected",
                    config.id
                ));
            }
        }
        for conflict in &config.conflicts
        {
            if is_another_enabled_mod_match(&enabled_ids, &config.id, conflict)
            {
                outcome.blockers.push(format!(
                    "{} conflicts with enabled mod matching `{conflict}`",
                    config.id
                ));
            }
        }
        if !config.manual_payloads.is_empty()
        {
            let tools: BTreeSet<&str> = config
                .manual_payloads
                .iter()
                .map(|payload| payload.tool.as_str())
                .collect();
            outcome.warnings.push(format!(
                "{} needs {} manual step(s) with {}{} (see `mod info {}`)",
                config.id,
                config.manual_payloads.len(),
                tools.into_iter().collect::<Vec<_>>().join(", "),
                manual_step_alternative_note(&config),
                config.id
            ));
        }
        // The original archive/folder is only needed to re-import or refresh;
        // the library copy still deploys. A moved download is worth knowing
        // before a refresh fails on it.
        if config.package.is_absolute() && !config.package.exists()
        {
            let detail = match repair_lossy_path(&config.package)
            {
                Some(repaired) => format!(
                    "stored package path `{}` is mis-encoded; the file exists as `{}` — run `mod repair-package {}`",
                    config.package.display(),
                    repaired.display(),
                    config.id
                ),
                None => format!(
                    "original package `{}` is missing; the library copy still deploys, but a re-import or refresh needs the package again",
                    config.package.display()
                ),
            };
            outcome.warnings.push(format!("{}: {detail}", config.id));
        }
        // A missing non-optional source is not fatal (materialize journals a
        // missing_source and moves on), but the run would silently skip it.
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        let mut bootstrap_roots = 0usize;
        let mut deployable_roots = 0usize;
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            // A root in the config is already the owner's selection: `optional`
            // records where it came from (an option/language/settings folder),
            // not whether a run copies it. Materialization deploys every
            // enabled root, so preflight must count it too.
            if !root.enabled
            {
                continue;
            }
            deployable_roots += 1;
            if root.kind.eq_ignore_ascii_case("bootstrap")
            {
                bootstrap_roots += 1;
                continue;
            }
            // The run refuses a root whose source or target leaves its folder,
            // but only on reaching it, after copying every root before it.
            let (Ok(relative), Ok(_)) = (
                path_from_package_root(&root.source),
                path_from_package_root(&root.target),
            ) else {
                outcome.blockers.push(format!(
                    "{}: install root `{}` -> `{}` leaves its folder, and the run would refuse it part-way through copying; correct the root or its target override in this profile",
                    config.id, root.source, root.target
                ));
                continue;
            };
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(relative)
            };
            if !source.exists()
            {
                outcome.warnings.push(format!(
                    "{}: install root `{}` source is missing ({}) and the run would skip it",
                    config.id,
                    root.source,
                    source.display()
                ));
            }
        }
        if bootstrap_roots > 0
        {
            outcome.warnings.push(format!(
                "{} has {bootstrap_roots} bootstrap root(s); runs skip them. `bootstrap-plan {profile_name}` lists the files and `bootstrap-install {}` installs a provider reversibly",
                config.id,
                config.id
            ));
        }
        let deployable_steps = config
            .manual_payloads
            .iter()
            .filter(|payload| !is_payload_inside_unselected_option(&config, payload))
            .count();
        if deployable_roots == 0 && deployable_steps == 0
        {
            push_no_content_warning(&mut outcome, &config);
        }
        else if deployable_roots == 0
        {
            push_manual_only_warning(&mut outcome, &config, deployable_steps);
        }
    }

    // Catalog and content hazards are adapter-selected strategies.
    if let Some(install) = discover_install_at(game_root)
    {
        push_content_hazards(
            &mut outcome,
            game_root,
            profile_name,
            install.adapter.content_hazard_kind(),
        )?;
    }
    // A run still applied and a disabled mod adopted in place leave mods in
    // the game folder the same way on every game.
    push_applied_run_warning(&mut outcome, game_root);
    push_disabled_in_place_warning(&mut outcome, game_root, profile_name);
    // File-overwrite reporting is adapter-neutral (GTA IV overlays and Saints
    // Row loose files conflict the same way), so it runs for every install.
    match super::compat::collect_profile_conflict_report(game_root, profile_name)
    {
        Ok(report) if !report.conflicts.is_empty() || !report.shadowed.is_empty() =>
        {
            outcome
                .warnings
                .extend(super::compat::file_conflict_warnings(&report.conflicts));
            for shadowed in &report.shadowed
            {
                outcome.warnings.push(format!(
                    "{} currently installs no copyable file: all {} of its target(s) are also provided by a higher-priority mod ({} wins {}). Enable only one or reorder them.",
                    shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
                ));
            }
        }
        Ok(_) => {}
        Err(err) => outcome.warnings.push(format!(
            "file conflicts could not be checked against profile content: {err}"
        )),
    }
    // External-tool steps can collide too: two mods that both require OpenIV to
    // apply a file at the same package path write the same destination.
    match super::compat::collect_manual_step_collisions(game_root, profile_name)
    {
        Ok(collisions) if !collisions.is_empty() => {
            let sample: Vec<String> = collisions
                .iter()
                .take(EVIDENCE_LIMIT)
                .map(|collision| {
                    format!("{} ({})", collision.path, collision.providers.join(", "))
                })
                .collect();
            outcome.warnings.push(format!(
                "{} external-tool step(s) name the same path in more than one mod; apply one. Examples: {}",
                collisions.len(),
                sample.join("; ")
            ));
        }
        Ok(_) => {}
        Err(err) => outcome.warnings.push(format!(
            "manual-step collisions could not be checked against profile content: {err}"
        )),
    }

    // Packages that declare what they write (OpenIV `.oiv`) can overlap inside
    // an archive even when their package paths differ.
    match super::compat::collect_manual_step_targets(game_root, profile_name)
    {
        Ok(report) => push_shared_step_warning(&mut outcome, &report),
        Err(err) => outcome.warnings.push(format!(
            "external-tool targets could not be checked against profile content: {err}"
        )),
    }
    // A copied file and an external-tool write to the same game path cannot be
    // decided by load order: the step runs after the copies and overwrites them.
    match super::compat::collect_cross_kind_collisions(game_root, profile_name)
    {
        Ok(collisions) =>
        {
            let undecided: Vec<&CrossKindCollision> = collisions
                .iter()
                .filter(|collision| collision.chosen.is_none())
                .collect();
            if !undecided.is_empty()
            {
                let sample: Vec<String> = undecided
                    .iter()
                    .take(EVIDENCE_LIMIT)
                    .map(|collision| {
                        format!(
                            "{} (copied: {}; step: {})",
                            collision.target,
                            collision.copies.join(", "),
                            collision.steps.join(", ")
                        )
                    })
                    .collect();
                outcome.warnings.push(format!(
                    "{} file(s) are copied by one mod and also written by another mod's external-tool step; applying the step overwrites the copy; record which provider to use with `step-choice <profile> <file> <provider>`. Examples: {}",
                    undecided.len(),
                    sample.join("; ")
                ));
            }
        }
        Err(err) => outcome.warnings.push(format!(
            "copy-vs-step collisions could not be checked against profile content: {err}"
        )),
    }
    // Runtime layers (ASI loaders, proxy DLLs, the ModLoader runtime) are never
    // copied by a run; two mods shipping the same file mean the user must pick
    // which provider's layer to install.
    match super::compat::collect_bootstrap_collisions(game_root, profile_name)
    {
        Ok(collisions) =>
        {
            let undecided: Vec<&BootstrapCollision> = collisions
                .iter()
                .filter(|collision| collision.chosen.is_none())
                .collect();
            if !undecided.is_empty()
            {
                let sample: Vec<String> = undecided
                    .iter()
                    .take(EVIDENCE_LIMIT)
                    .map(|collision| {
                        format!(
                            "{} ({})",
                            collision.target,
                            collision.providers.join(", ")
                        )
                    })
                    .collect();
                outcome.warnings.push(format!(
                    "{} runtime/bootstrap file(s) are provided by more than one enabled mod; runs never copy bootstrap roots, so install one provider's layer by hand and record it with `step-choice <profile> <file> <provider>`. Examples: {}",
                    undecided.len(),
                    sample.join("; ")
                ));
            }
        }
        Err(err) => outcome.warnings.push(format!(
            "bootstrap collisions could not be checked against profile content: {err}"
        )),
    }
    push_stale_step_choice_warning(&mut outcome, game_root, profile_name);
    push_online_policy_warning(&mut outcome, game_root, &profile);

    push_declared_findings(&mut outcome, game_root, profile_name);
    push_readme_conflict_warnings(&mut outcome, &profile);

    outcome.blockers.sort();
    outcome.blockers.dedup();
    outcome.warnings.sort();
    outcome.warnings.dedup();
    for warning in &outcome.warnings
    {
        log_warn!("preflight warning: {warning}");
    }
    if force
    {
        outcome.overrides = std::mem::take(&mut outcome.blockers);
        for override_line in &outcome.overrides
        {
            log_warn!("preflight override: {override_line}");
        }
    }
    return Ok(outcome);
}
