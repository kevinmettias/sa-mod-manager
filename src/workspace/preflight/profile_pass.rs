//! The full preflight pass over one profile: each enabled mod's checks, then the profile-wide findings, optionally verifying each library's tree.

use crate::workspace::declared_preflight::push_declared_findings;
use super::{log_warn, Path, ForceMode, HashDepth, PreflightOutcome, AppError, state_directory, read_profile_json, BTreeSet, read_mod_config_json, push_version_finding, has_review_requirement, is_another_enabled_mod_match, manual_step_alternative_note, repair_lossy_path, check_install_roots, InstallRootCheck, is_payload_inside_unselected_option, push_no_content_warning, push_manual_only_warning, push_content_hazards, push_applied_run_warning, push_disabled_in_place_warning, EVIDENCE_LIMIT, push_shared_step_warning, CrossKindCollision, BootstrapCollision, push_stale_step_choice_warning, push_online_policy_warning, push_readme_conflict_warnings, push_broken_order_rules};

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
    let game_version = super::super::game_compat::refresh_game_version(game_root).ok();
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
        match super::super::compat::winner_override_problems(game_root, profile_name)
        {
            Ok(problems) => outcome.blockers.extend(problems),
            Err(err) => outcome.warnings.push(format!(
                "winner overrides could not be checked against profile content: {err}"
            )),
        }
        // Rules naming a present mod that lacks their files decide nothing.
        if let Ok(idle) = super::super::compat::idle_winner_rules(game_root, profile_name)
        {
            outcome.warnings.extend(idle);
        }
    }
    let dependencies = super::super::dependencies::collect_dependency_status(game_root);

    // Asked once: whether the game's CLEO reads plugins from `CLEO/` only.
    let legacy_cleo = super::super::is_legacy_cleo_runtime(game_root);
    let cleo_layout = crate::workspace::cleo_layout(game_root);
    let relative_target = |path: &Path| {
        return path
            .strip_prefix(game_root)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"));
    };
    let cleo_folder_target = cleo_layout.as_ref().and_then(|layout| relative_target(&layout.folder));
    let cleo_plugins_target = cleo_layout.as_ref().and_then(|layout| relative_target(&layout.plugins));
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
                super::super::game_compat::evaluate_mod_game_compat(&config, &refresh.info);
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
        if let Some(shape) = config.shape.as_ref().map(|shape| shape.as_str())
            && has_review_requirement(shape)
            && config.review != Some(crate::model::ReviewState::Approved)
        {
            outcome.blockers.push(format!(
                "{} is a {} package awaiting review; approve it with `review <id> approved` after checking its install roots",
                config.id, shape
            ));
            review_blocked = true;
        }
        let needs_review = config.review == Some(crate::model::ReviewState::NeedsReview);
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
        if let Some(drift) = super::super::integrity::verify_library(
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
        let roots = check_install_roots(
            &InstallRootCheck {
                config: &config,
                entry,
                game_root,
                profile_name,
                legacy_cleo,
                cleo_folder_target: cleo_folder_target.clone(),
                cleo_plugins_target: cleo_plugins_target.clone(),
            },
            &mut outcome,
        )?;
        let bootstrap_roots = roots.bootstrap;
        let deployable_roots = roots.deployable;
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

    // Package-declared hazard rules, else adapter-selected compiled checks.
    push_content_hazards(&mut outcome, game_root, profile_name)?;
    // A run still applied and a disabled mod adopted in place leave mods in
    // the game folder the same way on every game.
    push_applied_run_warning(&mut outcome, game_root);
    push_disabled_in_place_warning(&mut outcome, game_root, profile_name);
    // File-overwrite reporting is adapter-neutral (GTA IV overlays and Saints
    // Row loose files conflict the same way), so it runs for every install.
    match super::super::compat::collect_profile_conflict_report(game_root, profile_name)
    {
        Ok(report) if !report.conflicts.is_empty() || !report.shadowed.is_empty() =>
        {
            outcome
                .warnings
                .extend(super::super::compat::file_conflict_warnings(&report.conflicts));
            outcome
                .warnings
                .extend(super::super::compat::conflict_plugin_warnings(
                    game_root,
                    &report.conflicts,
                ));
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
    match super::super::compat::collect_manual_step_collisions(game_root, profile_name)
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
    match super::super::compat::collect_manual_step_targets(game_root, profile_name)
    {
        Ok(report) => push_shared_step_warning(&mut outcome, &report),
        Err(err) => outcome.warnings.push(format!(
            "external-tool targets could not be checked against profile content: {err}"
        )),
    }
    // A copied file and an external-tool write to the same game path cannot be
    // decided by load order: the step runs after the copies and overwrites them.
    match super::super::compat::collect_cross_kind_collisions(game_root, profile_name)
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
    match super::super::compat::collect_bootstrap_collisions(game_root, profile_name)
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
    push_broken_order_rules(&mut outcome, game_root, profile_name);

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
