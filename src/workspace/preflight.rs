use crate::prelude::*;

/// How many sample entries a preflight finding lists.
const EVIDENCE_LIMIT: usize = 3;
const PROBLEM_SAMPLE_LIMIT: usize = 2;
/// A distinctive readme token is at least this long.
const MIN_TOKEN_CHARS: usize = 4;
use crate::game::ContentHazardKind;
use crate::workspace::declared_preflight::push_declared_findings;

/// The result of checking a profile before any mutation. Blockers stop the
/// action unless `--force`; with force they become recorded overrides.
#[derive(Clone, Debug, Default)]
pub(crate) struct PreflightOutcome
{
    pub(crate) blockers: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) overrides: Vec<String>,
}

impl PreflightOutcome
{
    pub(crate) fn is_blocked(&self) -> bool
    {
        return !self.blockers.is_empty();
    }

    pub(crate) fn blocker_message(&self) -> String
    {
        return format!(
            "profile preflight failed; rerun with --force to override:\n  {}",
            self.blockers.join("\n  ")
        );
    }
}

/// Shapes that a human must approve before the package may run. Kept here as
/// strings so a mod.json written by an older/newer version still gates.
fn has_review_requirement(shape: &str) -> bool
{
    return matches!(shape, "direct-game-tree" | "img-pack" | "installer-payload");
}

/// Whether another enabled mod (never `own_id` itself) matches a
/// `requires`/`conflicts` token, with the catalog's matcher (`=id` is exact).
/// A mod's own id must not satisfy its own requirement or trip its own
/// conflict: `proper_fixes_for_rosa_evolved` contains both `rosa_evolved` and
/// `proper_fixes`.
fn is_another_enabled_mod_match(enabled_ids: &BTreeSet<String>, own_id: &str, token: &str) -> bool
{
    return enabled_ids
        .iter()
        .filter(|id| !id.eq_ignore_ascii_case(own_id))
        .any(|id| super::compat::is_id_match(id, token));
}

pub(crate) fn preflight_profile(
    game_root: &Path,
    profile_name: &str,
    force: ForceMode,
) -> Result<PreflightOutcome, AppError>
{
    return preflight_profile_verified(game_root, profile_name, force, HashDepth::Quick);
}

/// Record an incompatible version as a blocker or a warning.
fn push_version_finding(
    outcome: &mut PreflightOutcome,
    mod_id: &str,
    display: &str,
    evaluation: &super::game_compat::GameCompatEvaluation,
)
{
    if evaluation.status != super::game_compat::GameCompatStatus::ExplicitIncompatible
    {
        return;
    }
    let line = format!("{mod_id} is outside the installed game version {display}: {}", evaluation.reason);
    if evaluation.policy.eq_ignore_ascii_case("block") && evaluation.explicit
    {
        outcome.blockers.push(line);
    }
    else
    {
        outcome.warnings.push(line);
    }
}

/// One profile member's install roots, checked as a run will copy them.
struct InstallRootCheck<'a>
{
    config: &'a ModConfigJson,
    entry: &'a ProfileModEntry,
    game_root: &'a Path,
    profile_name: &'a str,
    /// The game runs a CLEO that loads plugins from `CLEO/` only.
    legacy_cleo: bool,
}

/// How many of a mod's install roots are enabled, and how many of those are
/// bootstrap roots a run skips.
struct InstallRootCounts
{
    deployable: usize,
    bootstrap: usize,
}

/// Check each enabled install root a run copies. A root that leaves its
/// folder blocks the run, and a missing source is named: materialize
/// journals it and moves on, so the run would silently skip it. A source no
/// run may copy from (the game folder, the manager's own state) refuses the
/// run outright, forced or not.
fn check_install_roots(check: &InstallRootCheck<'_>, outcome: &mut PreflightOutcome) -> Result<InstallRootCounts, AppError>
{
    let config = check.config;
    let source_root = config
        .source_root
        .clone()
        .unwrap_or_else(|| config.package.clone());
    let mut counts = InstallRootCounts {
        deployable: 0,
        bootstrap: 0,
    };
    for root in effective_install_roots(&config.install_roots, &check.entry.root_overrides)
    {
        // A root in the config is already the owner's selection: `optional`
        // records where it came from (an option/language/settings folder),
        // not whether a run copies it. Materialization deploys every
        // enabled root, so preflight must count it too.
        if !root.enabled
        {
            continue;
        }
        counts.deployable = counts.deployable.saturating_add(1);
        if root.kind.eq_ignore_ascii_case("bootstrap")
        {
            counts.bootstrap = counts.bootstrap.saturating_add(1);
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
        if let Some(reason) = super::integrity::forbidden_copy_source(&source, check.game_root)
        {
            return Err(AppError::Usage(format!(
                "{}: install root `{}` copies from {}, {reason}; a run would copy the manager's own files, so even a forced run refuses it. Re-import the mod, or link its own working folder with dev-link",
                config.id,
                root.source,
                source.display()
            )));
        }
        if check.legacy_cleo && is_cleo5_plugin_target(&root.target)
        {
            outcome.warnings.push(format!(
                "{}: install root `{}` installs into CLEO/cleo_plugins, but this game runs CLEO 4, which loads plugins from CLEO/ only; `profile-root-target {} {} {} CLEO` moves it there",
                config.id,
                root.source,
                check.profile_name,
                config.id,
                command_word(&root.source)
            ));
        }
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
    return Ok(counts);
}

/// Whether an install root targets CLEO 5's plugin folder.
fn is_cleo5_plugin_target(target: &str) -> bool
{
    return normalize_path(target).trim_end_matches('/').eq_ignore_ascii_case("cleo/cleo_plugins");
}

/// Name each ordering rule the profile's load order breaks. The solver
/// honours a user rule, a mod's `priority_above` and the catalog's ordering
/// only in the order `load-order --apply` writes; a run deploys the profile's
/// own order, so a rule stored without that step decides nothing.
fn push_broken_order_rules(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let Ok(report) = super::plan_load_order(game_root, profile_name) else {
        return;
    };
    let position: BTreeMap<&str, i32> = report
        .order
        .iter()
        .map(|ordered| (ordered.id.as_str(), ordered.current_order))
        .collect();
    let honoured = report
        .constraints
        .iter()
        .filter(|constraint| constraint.status == super::load_order::LOAD_ORDER_STATUS_APPLIED);
    for constraint in honoured
    {
        let before = position.get(constraint.before.as_str());
        let after = position.get(constraint.after.as_str());
        let is_broken = before.zip(after).is_some_and(|(before, after)| before > after);
        if !is_broken
        {
            continue;
        }
        outcome.warnings.push(format!(
            "the load order puts `{}` after `{}`, against {}; a run deploys the profile's own order, so `load-order {profile_name} --apply` is what makes the rule count",
            constraint.before, constraint.after, constraint.reason
        ));
    }
}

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

    // Asked once: whether the game's CLEO reads plugins from `CLEO/` only.
    let legacy_cleo = super::is_legacy_cleo_runtime(game_root);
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
        let roots = check_install_roots(
            &InstallRootCheck {
                config: &config,
                entry,
                game_root,
                profile_name,
                legacy_cleo,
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

/// Dispatch catalog and content-hazard checks for one adapter strategy.
fn push_content_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    kind: ContentHazardKind,
) -> Result<(), AppError>
{
    return match kind
    {
        ContentHazardKind::SaCatalog => push_sa_catalog_hazards(outcome, game_root, profile_name),
        ContentHazardKind::GtaIv => push_gta_iv_hazards(outcome, game_root, profile_name),
        ContentHazardKind::GtaV => push_gta_v_hazards(outcome, game_root, profile_name),
        ContentHazardKind::SaintsRow => push_saints_row_hazards(outcome, game_root, profile_name),
    };
}

/// Semantic SA rules are advisory data; error-level findings block a run so a
/// known-bad combination cannot be materialized silently.
fn push_sa_catalog_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    for finding in check_profile_compat(game_root, profile_name)?
    {
        let line = compat_finding_line(&finding, profile_name);
        match finding.severity.as_str()
        {
            "error" => outcome.blockers.push(line),
            "warning" => outcome.warnings.push(line),
            _ => {}
        }
    }
    push_missing_runtime_warnings(outcome, game_root, profile_name)?;
    push_duplicate_plugin_warnings(outcome, game_root, profile_name);
    return Ok(());
}

/// A semantic blocker that only says what is wrong leaves the owner to guess
/// the command. Carry the matched mod ids and, where the rule declares one, the
/// profile fix that clears it.
fn compat_finding_line(finding: &super::compat::CompatFinding, profile_name: &str) -> String
{
    let mut line = format!("{}: {}", finding.rule, finding.message);
    if !finding.evidence.is_empty()
    {
        line.push_str(&format!(" ({})", finding.evidence.join("; ")));
    }
    match finding.kind.as_str()
    {
        "ignore_file" => {
            if let Some(file) = finding.fix.as_ref().and_then(|fix| fix.file.as_deref())
            {
                line.push_str(&format!(
                    " — fix: `profile-ignore {profile_name} {}` (or `doctor --fix`)",
                    command_word(file)
                ));
            }
        }
        // A conflict rule has no single safe automatic fix: the owner picks
        // which side to keep, and the evidence above names both mod ids.
        "conflict" => {
            line.push_str(&format!(
                " — fix: disable one of them with `profile-disable {profile_name} <id>`"
            ));
        }
        _ => {}
    }
    return line;
}

/// GTA IV content hazards that need no compatibility catalog: replaced
/// executables/archives and a mod-provided commandline.txt.
fn push_gta_iv_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_gta_iv_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "GTA IV content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// GTA V content hazards: replaced executables/archive and missing
/// ScriptHookV/dotnet loaders.
fn push_gta_v_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_gta_v_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "GTA V content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// Saints Row: Mods/ content without Juiced (SR2), and wholesale vpp
/// replacements (all Saints Row games).
fn push_saints_row_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_saints_row_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "Saints Row content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// Warn about shared external-tool targets that still have no recorded choice;
/// a target resolved with `step-choice` is the user's decision and stays quiet.
fn push_shared_step_warning(outcome: &mut PreflightOutcome, report: &ManualStepTargetReport)
{
    let undecided: Vec<&ManualStepTarget> = report
        .targets
        .iter()
        .filter(|target| target.chosen.is_none())
        .collect();
    if !undecided.is_empty()
    {
        let sample: Vec<String> = undecided
            .iter()
            .take(EVIDENCE_LIMIT)
            .map(|target| format!("{} ({})", target.target, target.providers.join(", ")))
            .collect();
        outcome.warnings.push(format!(
            "{} external-tool target(s) are written by more than one mod and no choice is recorded; apply one per target or record it with `step-choice`, or record every undecided target with `step-suggest --apply` (see `conflicts`). Examples: {}",
            undecided.len(),
            sample.join("; ")
        ));
    }
    if !report.unreadable.is_empty()
    {
        outcome.warnings.push(format!(
            "{} external-tool manifest(s) could not be read; their targets are not in the conflict check",
            report.unreadable.len()
        ));
    }
}

/// A single-player profile's isolation only holds for a managed launch: the
/// manager can add the adapter's verified offline arguments there, but a
/// manual launch is outside its control. Surface both cases before a run.
fn push_online_policy_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile: &ProfileJson,
)
{
    let Some(name) = profile
        .extra
        .get("online_policy")
        .and_then(serde_json::Value::as_str)
    else
    {
        return;
    };
    let Some(policy) = OnlinePolicy::from_name(name) else
    {
        return;
    };
    if policy != OnlinePolicy::SinglePlayer
    {
        return;
    }
    let Some(install) = discover_install_at(game_root) else
    {
        return;
    };
    let adapter = install.adapter;
    if !adapter.has_online_services()
    {
        return;
    }
    let arguments = adapter.verified_offline_launch_arguments();
    if arguments.is_empty()
    {
        outcome.warnings.push(format!(
            "profile `{}` is marked single-player, but {} has online services and no verified offline launch; managed launches are refused. Do not launch this profile manually while online.",
            profile.name,
            adapter.display_name()
        ));
        return;
    }
    outcome.warnings.push(format!(
        "profile `{}` is marked single-player; managed launches add `{}`. A manual launch must add the same argument yourself (for example in Steam launch options).",
        profile.name,
        arguments.join(" ")
    ));
}

/// Recorded `step_choices` that no longer match profile content do nothing;
/// preflight names them so a decision is re-recorded before a run.
fn push_stale_step_choice_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
)
{
    let Ok(problems) = super::compat::stale_step_choices(game_root, profile_name)
    else
    {
        return;
    };
    if problems.is_empty()
    {
        return;
    }
    let sample: Vec<String> = problems.iter().take(PROBLEM_SAMPLE_LIMIT).cloned().collect();
    outcome.warnings.push(format!(
        "{} recorded step choice(s) no longer match profile content; re-record with `step-choice` or clear with `step-unchoice`. Examples: {}",
        problems.len(),
        sample.join("; ")
    ));
}

/// Words too generic to identify a mod in an author's incompatibility line;
/// matching them would warn about unrelated mods.
const GENERIC_README_CONFLICT_WORDS: [&str; 21] = [
    "with", "from", "version", "latest", "other", "files", "file", "folder", "mods", "mod",
    "the", "and", "enb", "reshade", "preset", "presets", "shader", "shaders", "settings",
    "first", "main",
];

struct EnabledModFacts
{
    id: String,
    name: Option<String>,
    conflicts: Vec<ReadmeConflictEntry>,
}

/// The package's own readme can name mods it considers incompatible. Compare
/// each author line with the other enabled mods and warn on a plausible name
/// match, carrying the author's line as evidence; the manager cannot know
/// whether every variant/version mentioned is present, so this is a warning.
fn push_readme_conflict_warnings(outcome: &mut PreflightOutcome, profile: &ProfileJson)
{
    let mut mods = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        mods.push(EnabledModFacts {
            id: config.id,
            name: config.name,
            conflicts: config.readme_conflicts,
        });
    }
    for owner in &mods
    {
        push_owner_readme_conflicts(outcome, owner, &mods);
    }
}

fn push_owner_readme_conflicts(
    outcome: &mut PreflightOutcome,
    owner: &EnabledModFacts,
    mods: &[EnabledModFacts],
)
{
    for conflict in &owner.conflicts
    {
        let text = conflict_match_text(&conflict.text);
        let line = text.to_ascii_lowercase();
        // A config imported before the classifier learned this distinction may
        // still carry generic advice; never accuse a mod named by coincidence.
        if is_conditional_conflict_advice(&line)
        {
            continue;
        }
        for other in mods.iter().filter(|other| other.id != owner.id)
        {
            if !has_readme_conflict_name(&line, other, owner)
            {
                continue;
            }
            outcome.warnings.push(format!(
                "`{}` readme lists `{}` as incompatible: {} ({}); disable one or review the mod's instructions",
                owner.id, other.id, conflict.text, conflict.evidence
            ));
        }
    }
}

/// The part of a stored conflict entry that can name another mod. Entries
/// combine the bullet with the rule that declared it (`* Nude Mod — ## WARNING
/// Incompatible with German version!`). A warning/note rule describes the
/// bullet's own property, so only the rule's object names a mod; matching the
/// bullet too would accuse every mod that shares its words. List-shaped rules
/// ("These mods are NOT compatible with this preset:") keep the whole entry,
/// because there the bullet is the named target.
fn conflict_match_text(text: &str) -> &str
{
    let Some((_label, rule)) = text.split_once(" — ") else {
        return text;
    };
    let rule_head = rule
        .trim_start()
        .trim_start_matches(['#', '!'])
        .trim_start()
        .to_ascii_lowercase();
    let warning_rule = rule_head.starts_with("warning")
        || rule_head.starts_with("note")
        || rule_head.starts_with("caution");
    return if warning_rule { rule } else { text };
}

fn has_readme_conflict_name(
    line: &str,
    other: &EnabledModFacts,
    owner: &EnabledModFacts,
) -> bool
{
    // A token the author uses to name their own mod is the sentence's subject,
    // not a named target: "RoSA is not compatible with servers that modify the
    // map" must not accuse every mod whose name also contains RoSA.
    let subject_tokens = distinctive_tokens(owner);
    if has_tokens_mentioned_in_line(line, &other.id, &subject_tokens)
    {
        return true;
    }
    return other
        .name
        .as_deref()
        .is_some_and(|name| has_tokens_mentioned_in_line(line, name, &subject_tokens));
}

/// The tokens of a mod's id and name that can meaningfully name a mod: long
/// enough to be distinctive, not numeric, not generic mod vocabulary.
fn distinctive_tokens(facts: &EnabledModFacts) -> BTreeSet<String>
{
    let sources = std::iter::once(&facts.id).chain(facts.name.as_ref());
    let mut tokens = BTreeSet::new();
    for source in sources
    {
        for token in source
            .to_ascii_lowercase()
            .split(|character: char| !character.is_ascii_alphanumeric())
        {
            let distinctive = token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !GENERIC_README_CONFLICT_WORDS.contains(&token);
            if distinctive
            {
                tokens.insert(token.to_string());
            }
        }
    }
    return tokens;
}

/// Whether any distinctive token of `haystack` appears as a whole word in the
/// lowercased line. Numeric fragments, short words and generic mod vocabulary
/// are ignored, so "other ENB preset" cannot accuse every ENB mod.
fn has_tokens_mentioned_in_line(line: &str, haystack: &str, subject_tokens: &BTreeSet<String>) -> bool
{
    let words: BTreeSet<&str> = line
        .split(|character: char| !character.is_alphanumeric())
        .collect();
    let lower = haystack.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_alphanumeric())
        .any(|token| {
            token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !GENERIC_README_CONFLICT_WORDS.contains(&token)
                && !subject_tokens.contains(token)
                && words.contains(token)
        });
}

/// An enabled mod with nothing a run can deploy is invisible: no roots and no
/// manual step. When its content sits under option folders, the missing
/// selection is the fix, so name the choices and the re-import command.
fn push_no_content_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson)
{
    if config.available_options.is_empty()
    {
        outcome.warnings.push(format!(
            "{} is enabled but has no install roots or manual steps; a run would copy nothing (see `mod info {}`)",
            config.id, config.id
        ));
        return;
    }
    let listed: Vec<String> = config
        .available_options
        .iter()
        .take(EVIDENCE_LIMIT)
        .map(|option| format!("\"{option}\""))
        .collect();
    let hidden = config.available_options.len().saturating_sub(listed.len());
    let suffix = if hidden > 0
    {
        format!(", … {hidden} more")
    }
    else
    {
        String::new()
    };
    let sample = format!("{}{suffix}", listed.join(", "));
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: all of its content is under option folders and none is selected. Select one with `option {} <option> on` (choices: {}), or re-import {} with --include <option> (or --all-options)",
        config.id, config.id, sample, config.package.display()
    ));
}

/// A mod whose whole payload is manual steps copies nothing in a run. The
/// "needs N manual step(s)" note reads as a side task; for this mod it is
/// everything, so an enabled profile entry is otherwise a silent no-op. An
/// approval recorded before approvals required a root does not change that,
/// so the warning says so when one is present.
fn push_manual_only_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson, steps: usize)
{
    let approval = if config.review.as_deref() == Some("approved")
    {
        " Its approval does not make it install anything."
    }
    else
    {
        ""
    };
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: it has no install roots, and its {steps} manual step(s) are all of its content, done outside the manager or not at all.{approval} (see `mod info {}`)",
        config.id, config.id
    ));
}

/// A qualifier for the manual-step warning: the number includes steps that are
/// alternatives (one installer per choice, F56 groups) or that live inside
/// option folders and apply only when that option is included.
fn manual_step_alternative_note(config: &ModConfigJson) -> String
{
    let has_choice_groups = config
        .manual_payloads
        .iter()
        .any(|payload| payload.choice_group.is_some());
    let inside_options = config.manual_payloads.iter().any(|payload| {
        let path = normalize_path(&payload.path).to_ascii_lowercase();
        config.available_options.iter().any(|option| {
            let option = normalize_path(option).to_ascii_lowercase();
            !option.is_empty() && is_path_option_match(&path, &option)
        })
    });
    return match (has_choice_groups, inside_options)
    {
        (true, true) => {
            "; alternative installers (apply one per choice) and option-folder steps (apply only when included)"
                .to_string()
        }
        (true, false) => "; alternative installers — apply one per choice".to_string(),
        (false, true) => {
            "; option-folder steps apply only when that option is included".to_string()
        }
        (false, false) => String::new(),
    };
}

fn is_path_option_match(path: &str, option: &str) -> bool
{
    return path == option || path.starts_with(&format!("{option}/"));
}

/// Warn for each SA runtime the profile's deployed mods need that the game
/// lacks: a ModLoader mod's `modloader/<folder>` is read only by the ModLoader
/// ASI and a CLEO script runs only under the CLEO library. Without them the
/// run copied the files, preflight passed without a word, and the mods never
/// loaded (only `doctor` said the library was missing).
fn push_missing_runtime_warnings(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let deployed: Vec<(&ProfileModEntry, ModConfigJson)> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter_map(|entry| read_mod_config_json(&entry.config).ok().map(|config| (entry, config)))
        .filter(|(_, config)| crate::planning::is_mod_config_deployable(config))
        .collect();
    // A runtime the profile deploys itself (the CLEO library imported as a
    // mod) is there while the game runs, though cleanup removes it after. A
    // profile whose content cannot be indexed is reported by its own blocker.
    let targets = super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    for runtime in &SA_RUNTIMES
    {
        let installed = ASI_LOADER_FOLDERS
            .iter()
            .any(|folder| game_root.join(folder).join(runtime.asi).is_file())
            || super::compat::is_deployed_by_run(&targets, &ASI_LOADER_FOLDERS, runtime.asi);
        if installed
        {
            continue;
        }
        let needing: Vec<&str> = deployed
            .iter()
            .filter(|(entry, config)| (runtime.needed_by)(config, &entry.root_overrides))
            .map(|(entry, _)| entry.id.as_str())
            .collect();
        if needing.is_empty()
        {
            continue;
        }
        let sample: Vec<&str> = needing.iter().take(EVIDENCE_LIMIT).copied().collect();
        outcome.warnings.push(format!(
            "{} mod(s) install into {}/ (e.g. {}), but {} is not installed in this game (no {}): they will not load until it is",
            needing.len(),
            runtime.folder,
            sample.join(", "),
            runtime.name,
            runtime.asi
        ));
    }
    push_missing_asi_loader_warning(outcome, game_root, &deployed, &targets);
    push_inherited_modloader_skip_warning(outcome, game_root, profile_name, &deployed);
    return Ok(());
}

/// Every `.asi`, ModLoader's and CLEO's included, loads only through an ASI
/// loader. A profile deploying plugins onto a game without one passed
/// preflight, and none of them ever loaded.
fn push_missing_asi_loader_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
    targets: &BTreeSet<String>,
)
{
    if super::infrastructure::installed_asi_loader(game_root).is_some()
    {
        return;
    }
    let mut needing: Vec<String> = targets
        .iter()
        .filter(|target| target.ends_with(".asi"))
        .map(|target| target.rsplit('/').next().unwrap_or(target).to_string())
        .take(EVIDENCE_LIMIT)
        .collect();
    for runtime in &SA_RUNTIMES
    {
        let needed = deployed.iter().any(|(entry, config)| (runtime.needed_by)(config, &entry.root_overrides));
        if needed
        {
            needing.push(runtime.name.to_string());
        }
    }
    if needing.is_empty()
    {
        return;
    }
    let verb = if needing.len() == 1 { "needs" } else { "need" };
    outcome.warnings.push(format!(
        "{} {verb} an ASI loader, but there is no ASI loader in this game (Silent's keeps the game's vorbisFile.dll as vorbisHooked.dll; the Ultimate ASI Loader is a proxy such as dinput8.dll): no .asi loads until one is installed",
        needing.join(", ")
    ));
}

/// Warn when ModLoader skips enabled mod folders during a run. The run's
/// ModLoader profile inherits the user's active one, and ModLoader adds a
/// parent's IgnoreMods to its child's: no child loads a folder its parent
/// ignores. A parent's `ExcludeAllMods` is inherited too, and then only the
/// folders its IncludeMods name load. Either way every run copied the mod and
/// ModLoader never loaded it.
fn push_inherited_modloader_skip_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
)
{
    let Some(ini) = crate::planning::read_modloader_ini(game_root) else {
        return;
    };
    let active = crate::planning::modloader_active_profile(&ini);
    let parent = crate::planning::modloader_managed_parent(&active);
    let rules = crate::planning::ModLoaderLoadRules::for_child_of(&ini, &parent);
    // A folder the profile switches off itself is skipped by its own choice.
    let overrides = read_modloader_overrides(&state_directory(game_root), profile_name);
    let mut skipped: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (entry, config) in deployed
    {
        for folder in crate::planning::modloader_folders_of(config, &entry.root_overrides)
        {
            let switched_off = overrides
                .iter()
                .any(|(name, priority)| *priority <= 0 && name.eq_ignore_ascii_case(&folder));
            if rules.skips(&folder) && !switched_off
            {
                labels.push(format!("{folder} ({})", entry.id));
                skipped.push(folder);
            }
        }
    }
    if skipped.is_empty()
    {
        return;
    }
    let cause = if rules.is_excluding()
    {
        format!(
            "sets ExcludeAllMods (itself or through a profile it inherits), so only the folders [Profiles.{parent}.IncludeMods] names load; add them there to load them"
        )
    }
    else
    {
        // The entries to remove, as written: a pattern can name several folders.
        let entries = rules.ignores_naming(&skipped);
        format!(
            "lists them under [Profiles.{parent}.IgnoreMods] as `{}`, and an inherited ignore cannot be undone; remove those entries from modloader/modloader.ini to load them",
            entries.join("`, `")
        )
    };
    outcome.warnings.push(format!(
        "ModLoader will not load {} during a run: your ModLoader profile `{parent}`, which the run's profile inherits, {cause}",
        labels.join(", ")
    ));
}

/// A San Andreas runtime library some mods need, and which of a mod's roots
/// need it.
struct SaRuntime
{
    name: &'static str,
    asi: &'static str,
    folder: &'static str,
    needed_by: fn(&ModConfigJson, &BTreeMap<String, ProfileRootOverride>) -> bool,
}

const SA_RUNTIMES: [SaRuntime; 2] = [
    SaRuntime { name: "ModLoader", asi: "modloader.asi", folder: "modloader", needed_by: is_modloader_mod },
    SaRuntime { name: "CLEO", asi: "CLEO.asi", folder: "CLEO", needed_by: is_cleo_mod },
];

/// Where an ASI loader loads a runtime ASI from, relative to the game root.
const ASI_LOADER_FOLDERS: [&str; 3] = ["", "scripts", "plugins"];

fn is_modloader_mod(config: &ModConfigJson, overrides: &BTreeMap<String, ProfileRootOverride>) -> bool
{
    return !crate::planning::modloader_folders_of(config, overrides).is_empty();
}

fn is_cleo_mod(config: &ModConfigJson, overrides: &BTreeMap<String, ProfileRootOverride>) -> bool
{
    return crate::planning::effective_install_roots(&config.install_roots, overrides)
        .iter()
        .any(|root| {
            let target = normalize_path(&root.target);
            return target.split('/').next().is_some_and(|first| first.eq_ignore_ascii_case("cleo"));
        });
}

/// A plugin in two places a loader reads is loaded twice.
const MIN_DUPLICATE_LOCATIONS: usize = 2;

/// Warn for each plugin a run deploys that would load twice. The ASI loader
/// reads ASIs from the game folder, `scripts/` and `plugins/`; CLEO runs the
/// scripts in `CLEO/`; ModLoader loads both from any of its mod folders. One
/// plugin in two of those places (put there by the run, or a copy the game
/// already has) runs twice: the classic crash at start-up, or a script's
/// effect doubled. A copy the run replaces in place is one copy.
fn push_duplicate_plugin_warnings(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let targets = super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    let mut locations: BTreeMap<String, PluginCopies> = BTreeMap::new();
    for target in &targets
    {
        let Some(location) = plugin_load_location(target) else {
            continue;
        };
        locations
            .entry(location.name.to_string())
            .or_insert_with(|| PluginCopies { loader_folders: location.loader_folders, folders: BTreeSet::new() })
            .folders
            .insert(location.folder.to_string());
    }
    for (name, copies) in &mut locations
    {
        for folder in copies.loader_folders
        {
            let present = game_root.join(folder).join(name.as_str()).is_file();
            if present
            {
                copies.folders.insert((*folder).to_string());
            }
        }
        if copies.folders.len() < MIN_DUPLICATE_LOCATIONS
        {
            continue;
        }
        let places: Vec<String> = copies
            .folders
            .iter()
            .map(|folder| if folder.is_empty() { "the game folder".to_string() } else { format!("{folder}/") })
            .collect();
        outcome.warnings.push(format!(
            "{name} loads twice: after the run it is in {}, and every copy loads (a crash at start-up, or its effect doubled); keep one",
            places.join(" and ")
        ));
    }
}

/// Where one plugin will be: the folders its loader reads on disk, and the
/// folders the run and the game put copies in.
struct PluginCopies
{
    loader_folders: &'static [&'static str],
    folders: BTreeSet<String>,
}

/// The folders on disk a loader reads one kind of plugin from, besides any
/// folder of the ModLoader tree. Targets are case-folded.
struct PluginLoadFolders
{
    extension: &'static str,
    folders: &'static [&'static str],
}

const PLUGIN_LOAD_FOLDERS: [PluginLoadFolders; 2] = [
    PluginLoadFolders { extension: ".asi", folders: &ASI_LOADER_FOLDERS },
    PluginLoadFolders { extension: ".cs", folders: &["cleo"] },
];

/// A deployed plugin's place: the folder a loader reads it from and its name.
struct PluginLocation<'a>
{
    loader_folders: &'static [&'static str],
    folder: &'a str,
    name: &'a str,
}

/// Where a loader reads a deployed plugin from, when it reads it at all: one
/// of its own folders, or a folder inside the ModLoader tree.
fn plugin_load_location(target: &str) -> Option<PluginLocation<'_>>
{
    let kind = PLUGIN_LOAD_FOLDERS.iter().find(|kind| target.ends_with(kind.extension))?;
    let (folder, name) = target.rsplit_once('/').unwrap_or(("", target));
    let loader_folder = kind.folders.contains(&folder);
    let in_modloader = folder.split('/').next() == Some("modloader") && folder.contains('/');
    return (loader_folder || in_modloader).then_some(PluginLocation {
        loader_folders: kind.folders,
        folder,
        name,
    });
}

/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
/// Name the runs still applied to the game folder. Their mods stay there
/// while another run is prepared over them, so this profile would play with
/// them too. Runs stack (cleanup takes them out newest first), so this warns
/// rather than refuses.
fn push_applied_run_warning(outcome: &mut PreflightOutcome, game_root: &Path)
{
    let applied = super::gc::applied_runs(game_root);
    if applied.is_empty()
    {
        return;
    }
    let (runs, their, them) = if applied.len() == 1 { ("a run is", "its", "it") } else { ("runs are", "their", "them") };
    outcome.warnings.push(format!(
        "{runs} still applied to the game folder ({}); {their} mods stay there and this profile would play with them: clean {them} up first with `cleanup-run`, newest first",
        applied.join(", ")
    ));
}

/// Name disabled mods whose files lie in the game folder where they were
/// adopted. A run copies nothing for them either way, so the game goes on
/// loading them however the profile sets them. A `ModLoader` folder is the
/// exception: a run's `IgnoreMods` tells `ModLoader` to skip a disabled one.
fn push_disabled_in_place_warning(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    let loaded: Vec<&str> = profile
        .mods
        .iter()
        .filter(|entry| !entry.enabled && is_loaded_where_it_lies(game_root, &entry.config))
        .map(|entry| entry.id.as_str())
        .collect();
    if loaded.is_empty()
    {
        return;
    }
    let sample: Vec<&str> = loaded.iter().take(EVIDENCE_LIMIT).copied().collect();
    outcome.warnings.push(format!(
        "{} disabled mod(s) lie in the game folder where they were adopted ({}); a run cannot leave them out, so the game still loads them: move their files out of the game folder to stop that",
        loaded.len(),
        sample.join(", ")
    ));
}

/// Whether a mod's files are the game folder's own outside `ModLoader`: its
/// source lies in the game folder (not the manager's state) and a root
/// places it somewhere other than `modloader/`.
fn is_loaded_where_it_lies(game_root: &Path, config_path: &Path) -> bool
{
    let Ok(config) = read_mod_config_json(config_path) else {
        return false;
    };
    let Some(source) = config.source_root.as_deref() else {
        return false;
    };
    let in_game = super::integrity::is_inside_folder(source, game_root)
        && !crate::reporting::is_in_state_directory(source, game_root);
    let outside_modloader = config.install_roots.iter().any(|root| {
        let target = normalize_path(&root.target).to_ascii_lowercase();
        return root.enabled && target != "modloader" && !target.starts_with("modloader/");
    });
    return in_game && outside_modloader;
}

fn is_payload_inside_unselected_option(config: &ModConfigJson, payload: &ManualPayload) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    return config.available_options.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && !selected.contains(&option) && is_path_option_match(&path, &option)
    });
}

#[cfg(test)]
mod tests
{
    use super::*;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the preflight report under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 100;

    #[test]
    fn readme_conflict_names_match_whole_distinctive_tokens()
    {
        let owner = EnabledModFacts {
            id: "some_owner".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let enb = EnabledModFacts {
            id: "1464389030_simple_enb1.2by_danvsw".to_string(),
            name: Some("Simple ENB".to_string()),
            conflicts: Vec::new(),
        };
        // "ENB" alone is generic vocabulary; it must not accuse every ENB mod.
        assert!(!has_readme_conflict_name("any other enb preset", &enb, &owner));

        let fusion = EnabledModFacts {
            id: "gtaiv.eflc.fusionfix-v5.1.2".to_string(),
            name: Some("FusionFix".to_string()),
            conflicts: Vec::new(),
        };
        assert!(has_readme_conflict_name(
            "-latest fusionfix version with color filters and new graphic settings",
            &fusion,
            &owner
        ));
        assert!(!has_readme_conflict_name("-dxvk, dxwrapper, wined3d", &fusion, &owner));

        let dxvk = EnabledModFacts {
            id: "stutter_and_low_fps_fix_dxvk_2.3_stable".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        assert!(has_readme_conflict_name("-dxvk, dxwrapper", &dxvk, &owner));
    }

    #[test]
    fn a_warning_rule_names_its_object_not_the_bullet()
    {
        let warning_entry = "* Nude Mod — ## WARNING Incompatible with German version!";
        assert_eq!(
            conflict_match_text(warning_entry),
            "## WARNING Incompatible with German version!",
            "a warning rule describes the bullet, so only its object can name a mod"
        );
        let list_entry = "-DXVK — These mods are NOT compatible with this preset:";
        assert_eq!(
            conflict_match_text(list_entry),
            list_entry,
            "a list rule keeps the bullet as the named target"
        );
        let plain = "Incompatible with FusionFix";
        assert_eq!(conflict_match_text(plain), plain);

        let owner = EnabledModFacts {
            id: "gentlemen_of_the_row".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let stand_alone = EnabledModFacts {
            id: "sr2_female_nude_standalone_1-1-1558318499".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let german = EnabledModFacts {
            id: "german_version_patch".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let line = conflict_match_text(warning_entry).to_ascii_lowercase();
        assert!(!has_readme_conflict_name(&line, &stand_alone, &owner));
        assert!(has_readme_conflict_name(&line, &german, &owner));
    }

    #[test]
    fn an_incompatibility_line_does_not_accuse_by_ordinary_prose_or_subject()
    {
        let storyline = EnabledModFacts {
            id: "storyline_improvement-2952-v1-1766614258".to_string(),
            name: Some("Storyline Improvement".to_string()),
            conflicts: Vec::new(),
        };
        let first_person = EnabledModFacts {
            id: "first_person_mod_fixed".to_string(),
            name: Some("First Person Mod Fixed".to_string()),
            conflicts: Vec::new(),
        };
        let hd_cj = EnabledModFacts {
            id: "hd_carl_johnson_main_file-2483-latest-1584399292".to_string(),
            name: Some("HD Carl Johnson".to_string()),
            conflicts: Vec::new(),
        };
        // "for the first time" and "main.scm" are prose and payload vocabulary,
        // not names of the mods in the profile.
        let line = "of course it is not compatible with other mods that replace the main.scm and script.img files. always start a new game if you will use this mod for the first time.";
        assert!(!has_readme_conflict_name(line, &first_person, &storyline));
        assert!(!has_readme_conflict_name(line, &hd_cj, &storyline));

        // The author's own mod name is the sentence subject: "RoSA is not
        // compatible with servers ..." is not an accusation of the RoSA family.
        let rosa = EnabledModFacts {
            id: "rosa_evolved_june".to_string(),
            name: Some("RoSA Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let local_rosa = EnabledModFacts {
            id: "local_rosa_project_evolved".to_string(),
            name: Some("RoSA Project Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let proper_fixes = EnabledModFacts {
            id: "proper_fixes_for_rosa_evolved".to_string(),
            name: Some("Proper Fixes for RoSA Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let server_line =
            "rosa is not compatible with servers that heavily modify the map, usually servers with custom launchers.";
        assert!(!has_readme_conflict_name(server_line, &local_rosa, &rosa));
        assert!(!has_readme_conflict_name(server_line, &proper_fixes, &rosa));
    }

    #[test]
    fn review_gating_names_only_unapproved_risky_shapes()
    {
        assert!(has_review_requirement("direct-game-tree"));
        assert!(has_review_requirement("img-pack"));
        assert!(has_review_requirement("installer-payload"));
        assert!(!has_review_requirement("root-asi"));
        assert!(!has_review_requirement("cleo-package"));
    }

    #[test]
    fn risky_shape_blocks_and_force_records_an_override()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("risky");
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config_path = mod_dir.join("mod.json");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"risky","package":"x","shape":"direct-game-tree","review":"needs-review","install_roots":[]}"#,
        )
        .expect("write fixture");
        fs::write(
            profile_dir.join("risky.json"),
            format!(
                r#"{{"version":1,"name":"risky","game_root":"{}","mods":[{{"id":"risky","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let blocked = preflight_profile(&root, "risky", ForceMode::Unforced).expect("preflight runs");
        assert!(blocked.is_blocked());
        assert_eq!(blocked.blockers.len(), 1);

        let forced = preflight_profile(&root, "risky", ForceMode::Forced).expect("preflight runs");
        assert!(!forced.is_blocked());
        assert_eq!(forced.overrides.len(), 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn conflicting_mods_are_reported_before_a_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-conflict-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let mut configs = Vec::new();
        for id in conflicting_mods_are_reported_before_a_run_cases()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).expect("create fixture");
            fs::write(source.join("files").join("same.cs"), id.as_bytes()).expect("write fixture");
            let config_dir = state.join("mods").join(id);
            fs::create_dir_all(&config_dir).expect("create fixture");
            let config_path = config_dir.join("mod.json");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .expect("write fixture");
            configs.push(config_path);
        }
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                configs[0].display().to_string().replace('\\', "\\\\"),
                configs[1].display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
        assert!(outcome
            .warnings
            .iter()
            .any(|line| line.contains("shared by more than one mod") && line.contains("same.cs")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `conflicting_mods_are_reported_before_a_run`, declared apart from the logic that reads them.
    fn conflicting_mods_are_reported_before_a_run_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }

    /// The mods the fixture writes: id, enabled flag and its `requires` JSON.
    const SAMPLE_REQUIREMENT_CASES: [(&str, bool, &str); 2] =
        [("a", true, r#"["b"]"#), ("b", false, "[]")];

    #[test]
    fn preflight_reasons_about_the_mods_the_run_actually_deploys()
    {
        // The run skips a mod whose own mod.json is disabled. Preflight and
        // the conflict index counted it anyway: it satisfied another mod's
        // `requires` (that mod then ran without its dependency) and was
        // reported as sharing a file it never copies.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-deployed-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut configs = Vec::new();
        for (id, enabled, requires) in SAMPLE_REQUIREMENT_CASES
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).fixture("create fixture");
            fs::write(source.join("files").join("same.cs"), id.as_bytes()).fixture("write fixture");
            let config_path = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":{enabled},"requires":{requires},"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write fixture");
            configs.push(config_path);
        }
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                configs[0].display().to_string().replace('\\', "\\\\"),
                configs[1].display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
        assert!(
            outcome.blockers.iter().any(|line| line.contains("a requires `b`")),
            "b never deploys, so a's requirement is unmet: {:?}",
            outcome.blockers
        );
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("shared by more than one mod")),
            "only a copies same.cs: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn missing_non_optional_source_warns_without_blocking()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        // The library source is there; only the root's `files` folder is not.
        // A library source gone altogether blocks instead (see part_24).
        let source_root = state.join("library").join("gone").join("source");
        fs::create_dir_all(&source_root).expect("create fixture");
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
        assert!(!outcome.is_blocked());
        assert!(outcome
            .warnings
            .iter()
            .any(|line| line.contains("source is missing")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn enabled_mod_with_a_missing_config_blocks_before_copying()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-config-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let missing = state.join("mods").join("gone").join("mod.json");
        fs::write(
            profile_dir.join("m.json"),
            format!(
                r#"{{"version":1,"name":"m","game_root":"{}","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                missing.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "m", ForceMode::Unforced).expect("preflight runs");
        assert!(outcome.is_blocked());
        assert!(outcome
            .blockers
            .iter()
            .any(|line| line.contains("no readable mod.json") && line.contains("gone")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    /// The mods the fixture writes: id, requires JSON and conflicts JSON.
    const SAMPLE_CONFLICT_CASES: [(&str, &str, &str); 3] = [
        ("proper_fixes_for_rosa_evolved", r#"["rosa_evolved"]"#, r#"["proper_fixes"]"#),
        ("a", r#"["=b"]"#, "[]"),
        ("b", "[]", "[]"),
    ];

    #[test]
    fn a_mods_requires_and_conflicts_never_match_the_mod_itself()
    {
        // `requires`/`conflicts` tokens matched every enabled id by substring,
        // the mod's own included, and had no `=exact` form: a mod requiring
        // `rosa_evolved` satisfied itself (its real dependency went unchecked)
        // and one declaring `conflicts: ["proper_fixes"]` blocked against
        // itself, while `=b` (the documented exact form) never matched `b`.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-self-match-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut mods = Vec::new();
        for (id, requires, conflicts) in SAMPLE_CONFLICT_CASES
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
            fs::write(
                &config,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","install_roots":[],"requires":{requires},"conflicts":{conflicts}}}"#
                ),
            )
            .fixture("write fixture");
            mods.push(format!(
                r#"{{"id":"{id}","enabled":true,"load_order":100,"config":"{}"}}"#,
                config.display().to_string().replace('\\', "\\\\")
            ));
        }
        fs::write(
            state.join("profiles").join("s.json"),
            format!(r#"{{"version":1,"name":"s","mods":[{}]}}"#, mods.join(",")),
        )
        .fixture("write profile");

        let report = preflight_profile(&root, "s", ForceMode::Unforced).fixture("preflight runs");
        assert!(
            report
                .blockers
                .iter()
                .any(|line| line.contains("requires `rosa_evolved`")),
            "the real dependency is checked: {:?}",
            report.blockers
        );
        assert!(
            !report.blockers.iter().any(|line| line.contains("conflicts with")),
            "a mod does not conflict with itself: {:?}",
            report.blockers
        );
        assert!(
            !report.blockers.iter().any(|line| line.starts_with("a requires")),
            "`=b` is satisfied by the enabled mod b: {:?}",
            report.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn winner_naming_a_missing_mod_warns_without_blocking_the_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("a");
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config_path = mod_dir.join("mod.json");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"a","package":"a","install_roots":[]}"#,
        )
        .expect("write fixture");
        fs::write(
            profile_dir.join("w.json"),
            format!(
                r#"{{"version":1,"name":"w","game_root":"{}","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/a.dat":"missing"}}}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        // A run lets a winner decide only among a file's providers, so a rule
        // naming a missing mod decides nothing: the file goes by load order.
        // That is worth a warning (a typo, a stale rule), not a blocked run.
        let report = preflight_profile(&root, "w", ForceMode::Unforced).expect("preflight runs");
        assert!(!report.is_blocked(), "{:?}", report.blockers);
        assert!(report
            .warnings
            .iter()
            .any(|line| line.contains("winner") && line.contains("missing")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn manual_step_warning_names_alternatives_and_option_steps()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-steps-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("choices");
        let profiles = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "choices",
            "package": "x",
            "shape": "root-asi",
            "review": "auto",
            "install_roots": [],
            "available_options": ["Traffic"],
            "manual_payloads": [
                {
                    "path": "Traffic/A Version.oiv",
                    "tool": "OpenIV",
                    "reason": "",
                    "choice_group": "traffic"
                },
                {
                    "path": "Traffic/B Version.oiv",
                    "tool": "OpenIV",
                    "reason": "",
                    "choice_group": "traffic"
                }
            ]
        });
        let config_path = mod_dir.join("mod.json");
        fs::write(&config_path, config.to_string()).expect("write fixture");
        let profile = serde_json::json!({
            "version": 1,
            "name": "choices",
            "game_root": root.display().to_string(),
            "mods": [{
                "id": "choices",
                "enabled": true,
                "load_order": SAMPLE_LOAD_ORDER,
                "config": config_path.display().to_string()
            }]
        });
        fs::write(profiles.join("choices.json"), profile.to_string()).expect("write fixture");

        let report = preflight_profile(&root, "choices", ForceMode::Unforced).expect("preflight runs");
        let warning = report
            .warnings
            .iter()
            .find(|warning| warning.contains("manual step(s)"))
            .expect("manual steps are warned about");
        assert!(warning.contains("alternative installers"), "{warning}");
        assert!(warning.contains("option-folder steps"), "{warning}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn single_player_warning_names_the_verified_or_missing_offline_launch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let mut profile = ProfileJson {
            name: "sp".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "online_policy".to_string(),
            serde_json::json!("single-player"),
        );

        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let mut outcome = PreflightOutcome::default();
        push_online_policy_warning(&mut outcome, &root, &profile);
        assert!(
            outcome
                .warnings
                .iter()
                .any(|warning| warning.contains("refused") && warning.contains("single-player")),
            "{:?}",
            outcome.warnings
        );

        fs::remove_file(root.join("GTAIV.exe")).expect("remove fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let mut outcome = PreflightOutcome::default();
        push_online_policy_warning(&mut outcome, &root, &profile);
        assert!(
            outcome
                .warnings
                .iter()
                .any(|warning| warning.contains("-scofflineonly")),
            "{:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn bootstrap_roots_point_at_the_plan_and_install_commands()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                root.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        let warning = report
            .warnings
            .iter()
            .find(|warning| warning.contains("bootstrap root(s)"))
            .fixture("bootstrap roots are warned about");
        assert!(warning.contains("bootstrap-plan p"), "{warning}");
        assert!(warning.contains("bootstrap-install m"), "{warning}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_missing_original_package_is_reported_without_blocking()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-package-gone-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("moved").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("a.cs"), b"script").fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let config_path = state.join("mods").join("moved").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent"))
            .fixture("create fixture");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"moved","package":"Z:/deleted/download.7z","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "moved".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!report.is_blocked(), "{:?}", report.blockers);
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.contains("original package")
                    && warning.contains("deleted/download.7z")),
            "a moved download is named: {:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_root_the_run_would_refuse_blocks_the_run_before_any_copy()
    {
        // A run refuses a root whose source or target leaves its folder, but
        // only once it reaches that root: everything before it was copied and
        // then rolled back. Preflight skipped such a root without a word.
        // Like an unreadable mod.json, it now blocks the run up front.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-unsafe-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("m").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("a.cs"), b"x").fixture("write fixture");
        let config_dir = state.join("mods").join("m");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        // A target override saved before targets were checked when set.
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{
                    "id": "m",
                    "enabled": true,
                    // literal: allow: the fixture value is the specimen under judgment
                    "load_order": 100,
                    "config": config_path.display().to_string(),
                    "root_overrides": {"files": {"target": "../outside"}}
                }]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
        assert!(outcome.is_blocked(), "{:?}", outcome.warnings);
        assert!(
            outcome.blockers.iter().any(|line| line.contains("../outside")),
            "{:?}",
            outcome.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_missing_library_source_is_a_finding_not_a_failed_preflight()
    {
        // The library check walked the mod's source folder to compare it with
        // its import record. With the folder gone (deleted by hand, a failed
        // move) the walk's error ended the whole preflight, so the owner got
        // a bare file-system error instead of the finding that names the mod.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-missing-library-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let library = state.join("library").join("gone");
        fs::create_dir_all(&library).fixture("create fixture");
        fs::write(
            library.join("import.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "imported_unix": 1,
                // literal: allow: the fixture value is the specimen under judgment
                "entry_count": 2,
                "operation_count": 1,
                "archive_sha256": null,
                "source_tree_sha256": null,
                // literal: allow: the fixture value is the specimen under judgment
                "file_count": 2,
                // literal: allow: the fixture value is the specimen under judgment
                "total_bytes": 10
            })
            .to_string(),
        )
        .fixture("write import record");
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "source_root": library.join("source").display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "gone", "enabled": true, "load_order": 100, "config": config_path.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight reports, not fails");
        assert!(
            outcome.blockers.iter().chain(outcome.warnings.iter()).any(|line| line.contains("gone")),
            "the missing library source is named: {:?} {:?}",
            outcome.blockers,
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_root_setting_follows_its_root_or_is_reported()
    {
        // A profile keys its per-root settings by the root's exact source
        // spelling. An update that re-cased a root (`CLEO` -> `cleo`, one
        // folder on Windows) silently dropped the setting, and one that
        // renamed a root left it matching nothing, so a root the owner had
        // disabled was deployed again without a word.
        let roots = vec![ModInstallRootJson {
            source: "cleo".to_string(),
            target: "cleo".to_string(),
            kind: "cleo".to_string(),
            enabled: true,
            optional: false,
        }];
        let mut overrides = BTreeMap::new();
        overrides.insert(
            "CLEO".to_string(),
            ProfileRootOverride { enabled: Some(false), target: None },
        );
        assert!(
            crate::planning::effective_install_roots(&roots, &overrides).is_empty(),
            "the disabled root stays disabled whatever its case"
        );

        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-orphan-override-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("m").join("source");
        fs::create_dir_all(source.join("Optional").join("HD Textures")).fixture("create fixture");
        fs::write(source.join("Optional").join("HD Textures").join("a.txd"), b"x").fixture("write fixture");
        let config = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "m", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Optional/HD Textures", "target": "modloader/hd", "kind": "modloader", "enabled": true, "optional": true}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        // The setting the owner made before the update renamed the root.
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "m", "enabled": true, "load_order": 100, "config": config.display().to_string(),
                          "root_overrides": {"Optional/HD": {"enabled": false}}}]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            outcome.warnings.iter().any(|line| line.contains("Optional/HD")),
            "the orphaned setting is named: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn an_asi_the_loader_would_load_twice_is_reported()
    {
        // The ASI loader loads plugins from the game folder, scripts/ and
        // plugins/, and ModLoader from its mod folders. A run putting
        // SilentPatchSA.asi in the game folder beside the copy the owner keeps
        // in scripts/ had it loaded twice, the classic crash at start-up, and
        // preflight said nothing. A copy the run replaces in place is one copy.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-duplicate-asi-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("patch").join("source");
        fs::create_dir_all(source.join("Patch")).fixture("create fixture");
        fs::write(source.join("Patch").join("SilentPatchSA.asi"), b"asi").fixture("write fixture");
        let config = state.join("mods").join("patch").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "patch", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Patch", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "patch", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(root.join("scripts")).fixture("create fixture");
        fs::write(root.join("scripts").join("SilentPatchSA.asi"), b"owner").fixture("write fixture");
        let twice = |outcome: &PreflightOutcome| {
            return outcome
                .warnings
                .iter()
                .any(|line| line.to_ascii_lowercase().contains("silentpatchsa.asi") && line.contains("scripts/"));
        };

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(twice(&outcome), "the second copy is named: {:?}", outcome.warnings);

        fs::remove_file(root.join("scripts").join("SilentPatchSA.asi")).fixture("remove the owner's copy");
        fs::write(root.join("SilentPatchSA.asi"), b"owner").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("loads twice")),
            "a copy the run replaces in place is one copy: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_cleo_script_two_loaders_would_run_is_reported()
    {
        // CLEO runs the scripts in CLEO/, and ModLoader's CLEO support runs a
        // script anywhere in a mod folder. A ModLoader mod shipping speed.cs
        // beside the CLEO/speed.cs the game already has ran it twice, and
        // preflight said nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-duplicate-cs-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("speedo").join("source");
        fs::create_dir_all(source.join("Speedo")).fixture("create fixture");
        fs::write(source.join("Speedo").join("speed.cs"), b"script").fixture("write fixture");
        let config = state.join("mods").join("speedo").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "speedo", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Speedo", "target": "modloader/speedo", "kind": "modloader", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "speedo", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        fs::write(root.join("CLEO").join("speed.cs"), b"owner").fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            outcome.warnings.iter().any(|line| line.contains("speed.cs") && line.contains("cleo/")),
            "the second copy is named: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn plugins_on_a_game_without_an_asi_loader_are_reported()
    {
        // No .asi loads without an ASI loader, ModLoader and CLEO included. A
        // profile deploying SilentPatchSA.asi onto a game that has only its
        // own vorbisFile.dll passed preflight without a word, and the plugin
        // never loaded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-asi-loader-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("vorbisFile.dll"), b"the game's own").fixture("write fixture");
        let source = state.join("library").join("patch").join("source");
        fs::create_dir_all(source.join("Patch")).fixture("create fixture");
        fs::write(source.join("Patch").join("SilentPatchSA.asi"), b"asi").fixture("write fixture");
        let config = state.join("mods").join("patch").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "patch", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Patch", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "patch", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let loader_missing = |outcome: &PreflightOutcome| {
            return outcome.warnings.iter().any(|line| line.contains("no ASI loader"));
        };

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(loader_missing(&outcome), "the missing loader is named: {:?}", outcome.warnings);

        // Silent's ASI loader keeps the game's library as vorbisHooked.dll.
        fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!loader_missing(&outcome), "an installed loader is enough: {:?}", outcome.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_folder_the_inherited_modloader_profile_skips_is_reported()
    {
        // The run's ModLoader profile inherits the user's active one, and
        // ModLoader adds a parent's IgnoreMods to its child's: no child can
        // load a folder its parent ignores. A parent's ExcludeAllMods is
        // inherited as well, and then only its IncludeMods load. An enabled
        // mod in either case was copied by every run and never loaded, and
        // preflight said nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-inherited-ignore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::create_dir_all(root.join("modloader")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
        fs::write(root.join("modloader.asi"), b"asi").fixture("write fixture");
        let source = state.join("library").join("skygfx").join("source");
        fs::create_dir_all(source.join("SkyGfx")).fixture("create fixture");
        fs::write(source.join("SkyGfx").join("skygfx.asi"), b"asi").fixture("write fixture");
        let config = state.join("mods").join("skygfx").join("mod.json");
        fs::create_dir_all(state.join("mods").join("skygfx")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "skygfx", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "SkyGfx", "target": "modloader/SkyGfx", "kind": "modloader", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "skygfx", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let ini = root.join("modloader").join("modloader.ini");
        let warned = |root: &Path, needle: &str| {
            let outcome = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
            return outcome
                .warnings
                .iter()
                .any(|line| line.contains("SkyGfx") && line.contains(needle));
        };

        // The user switched a folder pattern off in their own profile.
        fs::write(&ini, "[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nsky*\r\n")
            .fixture("write fixture");
        assert!(warned(&root, "IgnoreMods"), "the inherited ignore is named");
        assert!(warned(&root, "`sky*`"), "the entry to remove is named as written");

        // The user's profile loads only what it includes; its parent sets that.
        fs::write(
            &ini,
            "[Profiles.Base.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.Config]\r\nParents = Base\r\n\r\n[Profiles.Default.IncludeMods]\r\nOther Mod\r\n",
        )
        .fixture("write fixture");
        assert!(warned(&root, "ExcludeAllMods"), "the inherited exclusion is named");

        // Included by name, in any case, the folder loads.
        fs::write(
            &ini,
            "[Profiles.Default.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.IncludeMods]\r\nskygfx\r\n",
        )
        .fixture("write fixture");
        assert!(!warned(&root, "ExcludeAllMods"), "an included folder loads");

        // Nothing ignores it: no warning.
        fs::write(&ini, "[Profiles.Default.IgnoreMods]\r\nOther Mod\r\n").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("SkyGfx")),
            "a folder nothing ignores is not reported: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_mod_whose_whole_library_source_is_gone_blocks_the_run()
    {
        // A library source that lost files blocks a run ("re-import the
        // package"), but only while the mod's import record survives. With the
        // whole library folder gone (deleted, or a profile bundle imported on
        // another machine) preflight only warned per root, and the run
        // reported success having deployed nothing of the mod. A source kept
        // in place outside the library (a dev link, an adopted folder) still
        // only warns.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-library-gone-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let write_mod = |id: &str, source: &Path| {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1, "id": id, "package": "x",
                    "source_root": source.display().to_string(), "enabled": true,
                    "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            return config;
        };
        let library = write_mod("shared", &state.join("library").join("shared").join("source"));
        let in_place = write_mod("devlink", &root.join("work").join("devlink"));
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                "mods": [
                    // literal: allow: the fixture value is the specimen under judgment
                    {"id": "shared", "enabled": true, "load_order": 100, "config": library.display().to_string()},
                    // literal: allow: the fixture value is the specimen under judgment
                    {"id": "devlink", "enabled": true, "load_order": 200, "config": in_place.display().to_string()}
                ]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        assert!(
            outcome.blockers.iter().any(|line| line.starts_with("shared library source is missing") && line.contains("re-import")),
            "the missing library source blocks the run: {:?}",
            outcome.blockers
        );
        assert!(
            !outcome.blockers.iter().any(|line| line.contains("devlink")),
            "a missing in-place source only warns: {:?}",
            outcome.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    /// Load orders for the two fixture mods: the first loads before the second.
    const EARLIER_LOAD_ORDER: i32 = 100;
    const LATER_LOAD_ORDER: i32 = 200;

    #[test]
    fn a_winner_rule_that_matches_no_file_is_named()
    {
        // `profile-winner p data/handling.cfg a` for two ModLoader mods was
        // accepted and decided nothing: their files land in
        // modloader/<folder>/data/handling.cfg, which the pattern does not
        // match. Preflight named only a rule whose mod lacked the files it
        // matched, never one that matched no file at all.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-idle-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut mods = Vec::new();
        for (id, order) in [("a", EARLIER_LOAD_ORDER), ("b", LATER_LOAD_ORDER)]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("data")).fixture("create fixture");
            fs::write(source.join("data").join("handling.cfg"), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            mods.push(serde_json::json!({"id": id, "enabled": true, "load_order": order, "config": config.display().to_string()}));
        }
        let profile = serde_json::json!({
            "version": 1, "name": "p", "mods": mods,
            "winners": {"data/handling.cfg": "a"}
        });
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        assert!(
            report.warnings.iter().any(|warning| warning.contains("matches no file") && warning.contains("modloader/a/data/handling.cfg")),
            "{:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn the_missing_asi_loader_warning_agrees_with_what_it_names()
    {
        // With one thing needing an ASI loader the warning read "ModLoader
        // need an ASI loader".
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-asi-loader-verb-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let write_mod = |id: &str, file: &str, target: &str, kind: &str| {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(file), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": target, "kind": kind, "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            return serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()});
        };
        let car = write_mod("car", "car.dff", "modloader/car", "modloader");
        let plugin = write_mod("plugin", "plugin.asi", ".", "asi");
        let warning_for = |mods: Vec<serde_json::Value>| {
            let profile = serde_json::json!({"version": 1, "name": "p", "mods": mods});
            fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");
            let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
            return report.warnings.into_iter().find(|warning| warning.contains("an ASI loader, but")).unwrap_or_default();
        };

        let one = warning_for(vec![car.clone()]);
        assert!(one.starts_with("ModLoader needs an ASI loader"), "{one}");
        let two = warning_for(vec![car, plugin]);
        assert!(two.contains(" need an ASI loader"), "{two}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_run_still_applied_is_named_before_another_is_prepared()
    {
        // `prepare-run solo` while profile `first`'s run was still applied
        // said nothing: the earlier run's mods stayed in the game folder, and
        // `solo` played with them. A permanent install, a rebuild and a state
        // restore all refuse in that state; a run stacks, so preflight names it.
        // The check is the same on every game, not only San Andreas.
        for exe in ["gta_sa.exe", "GTA5.exe"]
        {
            assert_applied_run_named(exe);
        }
    }

    fn assert_applied_run_named(exe: &str)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-applied-run-{}-{}-{}",
            std::process::id(),
            unix_now(),
            exe
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join(exe), b"exe").fixture("write fixture");
        let write_profile = |profile: &str, id: &str| {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(format!("{id}.txt")), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            let mods = vec![serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()})];
            let profile_document = serde_json::json!({"version": 1, "name": profile, "mods": mods});
            fs::write(state.join("profiles").join(format!("{profile}.json")), profile_document.to_string())
                .fixture("write fixture");
        };
        write_profile("first", "car");
        write_profile("solo", "bike");
        let journal = crate::planning::materialize_profile_for_run_preflighted_with_force(
            &root,
            "first",
            Activation::LeaveInactive,
            ForceMode::Unforced,
        )
        .fixture("prepare the first run");
        let txid = journal.file_stem().and_then(OsStr::to_str).unwrap_or_default().to_string();

        let report = preflight_profile(&root, "solo", ForceMode::Unforced).fixture("preflight");

        assert!(
            report.warnings.iter().any(|warning| warning.contains("still applied") && warning.contains(&txid)),
            "{:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_disabled_mod_whose_files_lie_in_the_game_is_named()
    {
        // A mod adopted where it lies (`scripts/` here) has its files in the
        // game folder whether the profile enables it or not. Disabling it in
        // a profile planned nothing and said nothing, and the game went on
        // loading it. A ModLoader folder is the exception: the run's
        // IgnoreMods keeps ModLoader from loading a disabled one.
        // The check is the same on every game, not only San Andreas.
        for exe in ["gta_sa.exe", "GTA5.exe"]
        {
            assert_disabled_in_place_named(exe);
        }
    }

    fn assert_disabled_in_place_named(exe: &str)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-disabled-in-place-{}-{}-{}",
            std::process::id(),
            unix_now(),
            exe
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join(exe), b"exe").fixture("write fixture");
        let adopted = |id: &str, folder: &str, kind: &str| {
            let source = root.join(folder);
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(format!("{id}.dat")), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": source.display().to_string(), "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": folder, "kind": kind, "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            return serde_json::json!({"id": id, "enabled": false, "config": config.display().to_string()});
        };
        let scripts = adopted("local_scripts", "scripts", "scripts");
        let car = adopted("local_car", "modloader/Car", "modloader");
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": [scripts, car]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let named: Vec<&String> = report.warnings.iter().filter(|warning| warning.contains("disabled")).collect();
        assert!(named.iter().any(|warning| warning.contains("local_scripts")), "{:?}", report.warnings);
        assert!(!named.iter().any(|warning| warning.contains("local_car")), "{:?}", report.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_mod_sourced_from_the_game_folder_is_refused_even_forced()
    {
        // A mod whose source is the game folder (a dev link made before such
        // links were refused, or a hand-edited mod.json) passed preflight: a
        // run copied the whole game into the mod's target, the manager's
        // environments, library and journals included, so each run held the
        // game again. Forcing a run must not allow that either. A mod's own
        // library and a folder in the game (a mod used in place) still pass.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-game-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let library = state.join("library").join("lib").join("source");
        fs::create_dir_all(&library).fixture("create fixture");
        fs::write(library.join("lib.dat"), b"lib").fixture("write fixture");
        let in_place = root.join("scripts");
        fs::create_dir_all(&in_place).fixture("create fixture");
        let sources = [("whole", root.clone()), ("state", state.clone()), ("lib", library), ("local", in_place)];
        let mut members: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
        for (id, source) in &sources
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": source.display().to_string(), "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            members.insert(id, serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()}));
        }
        let write_profile = |name: &str, ids: &[&str]| {
            let picked: Vec<&serde_json::Value> = ids.iter().filter_map(|id| members.get(id)).collect();
            let profile = serde_json::json!({"version": 1, "name": name, "mods": picked});
            fs::write(state.join("profiles").join(format!("{name}.json")), profile.to_string()).fixture("write fixture");
        };
        write_profile("whole", &["whole"]);
        write_profile("state", &["state"]);
        write_profile("fine", &["lib", "local"]);

        for profile in ["whole", "state"]
        {
            let refused = preflight_profile(&root, profile, ForceMode::Forced);
            let message = refused.err().map_or_else(String::new, |err| err.to_string());
            assert!(message.contains("copies from"), "{profile}: {message}");
        }
        let fine = preflight_profile(&root, "fine", ForceMode::Unforced).fixture("preflight");
        assert!(fine.blockers.is_empty(), "{:?}", fine.blockers);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The fixture's order: `early` loads before `late`.
    const EARLY_LOAD_ORDER: i32 = 100;
    const LATE_LOAD_ORDER: i32 = 200;

    #[test]
    fn an_order_rule_the_load_order_breaks_is_named()
    {
        // `load-order <profile> --rule late early` stored a rule that `late`
        // loads before `early`, and `load-order` showed it as applied, but
        // only `--apply` writes the order. Every run deployed the profile's
        // own order against the rule, and nothing before the run said so.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-order-rule-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut members = Vec::new();
        for (id, load_order) in [("early", EARLY_LOAD_ORDER), ("late", LATE_LOAD_ORDER)]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("data")).fixture("create fixture");
            fs::write(source.join("data").join(format!("{id}.dat")), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "data", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            members.push(serde_json::json!({"id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string()}));
        }
        let rule = serde_json::json!({"before": "late", "after": "early"});
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": members, "load_order_rules": [rule]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let named = report
            .warnings
            .iter()
            .any(|warning| warning.contains("`late`") && warning.contains("`early`") && warning.contains("--apply"));
        assert!(named, "{:?}", report.warnings);
        crate::workspace::apply_load_order(&root, "p").fixture("apply the order");
        let applied = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!applied.warnings.iter().any(|warning| warning.contains("--apply")), "{:?}", applied.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_plugin_imported_for_cleo_5_on_a_cleo_4_game_is_named()
    {
        // A mod imported before plugins followed the installed CLEO keeps its
        // `CLEO/cleo_plugins` root. On a CLEO 4 game nothing loads from
        // there, and a run deployed it without a word.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-cleo4-plugin-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("CLEO.asi"), b"cleo4").fixture("write fixture");
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        let source = state.join("library").join("ini").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("IniFiles.cleo"), b"plugin").fixture("write fixture");
        let config = state.join("mods").join("ini").join("mod.json");
        fs::create_dir_all(state.join("mods").join("ini")).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": "ini", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "IniFiles.cleo", "target": "CLEO/cleo_plugins", "kind": "cleo_plugins", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "ini", "enabled": true, "config": config.display().to_string()}]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let named = report
            .warnings
            .iter()
            .any(|warning| warning.contains("CLEO 4") && warning.contains("profile-root-target p ini IniFiles.cleo CLEO"));
        assert!(named, "{:?}", report.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn the_cleo_4_plugin_fix_quotes_a_source_with_spaces()
    {
        // The suggested `profile-root-target` command carried the install
        // root as typed, so a root with a space split into two arguments and
        // the command it named failed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-cleo4-spaced-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("CLEO.asi"), b"cleo4").fixture("write fixture");
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        let source = state.join("library").join("ini").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("Ini Files.cleo"), b"plugin").fixture("write fixture");
        let config = state.join("mods").join("ini").join("mod.json");
        fs::create_dir_all(state.join("mods").join("ini")).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": "ini", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "Ini Files.cleo", "target": "CLEO/cleo_plugins", "kind": "cleo_plugins", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "ini", "enabled": true, "config": config.display().to_string()}]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let quoted = report
            .warnings
            .iter()
            .any(|warning| warning.contains("`profile-root-target p ini \"Ini Files.cleo\" CLEO`"));
        assert!(quoted, "{:?}", report.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

#[cfg(test)]
mod preflight_tests_extra;
