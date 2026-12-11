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
fn shape_requires_review(shape: &str) -> bool
{
    return matches!(shape, "direct-game-tree" | "img-pack" | "installer-payload");
}

/// Whether another enabled mod (never `own_id` itself) matches a
/// `requires`/`conflicts` token, with the catalog's matcher (`=id` is exact).
/// A mod's own id must not satisfy its own requirement or trip its own
/// conflict: `proper_fixes_for_rosa_evolved` contains both `rosa_evolved` and
/// `proper_fixes`.
fn another_enabled_mod_matches(enabled_ids: &BTreeSet<String>, own_id: &str, token: &str) -> bool
{
    return enabled_ids
        .iter()
        .filter(|id| !id.eq_ignore_ascii_case(own_id))
        .any(|id| super::compat::id_matches(id, token));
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
                .map(|config| crate::planning::mod_config_deploys(&config))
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
        let mut review_blocked = false;
        if let Some(shape) = config.shape.as_deref()
            && shape_requires_review(shape)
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
            let satisfied_by_mod = another_enabled_mod_matches(&enabled_ids, &config.id, required);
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
            if another_enabled_mod_matches(&enabled_ids, &config.id, conflict)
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
            let Ok(relative) = path_from_package_root(&root.source) else {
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
            .filter(|payload| !payload_inside_unselected_option(&config, payload))
            .count();
        if deployable_roots == 0 && deployable_steps == 0
        {
            push_no_content_warning(&mut outcome, &config);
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
                    " — fix: `profile-ignore {profile_name} {file}` (or `doctor --fix`)"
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
            if !mod_named_in_readme_conflict(&line, other, owner)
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

fn mod_named_in_readme_conflict(
    line: &str,
    other: &EnabledModFacts,
    owner: &EnabledModFacts,
) -> bool
{
    // A token the author uses to name their own mod is the sentence's subject,
    // not a named target: "RoSA is not compatible with servers that modify the
    // map" must not accuse every mod whose name also contains RoSA.
    let subject_tokens = distinctive_tokens(owner);
    if tokens_mentioned_in_line(line, &other.id, &subject_tokens)
    {
        return true;
    }
    return other
        .name
        .as_deref()
        .is_some_and(|name| tokens_mentioned_in_line(line, name, &subject_tokens));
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
fn tokens_mentioned_in_line(line: &str, haystack: &str, subject_tokens: &BTreeSet<String>) -> bool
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
            !option.is_empty() && path_matches_option(&path, &option)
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

fn path_matches_option(path: &str, option: &str) -> bool
{
    return path == option || path.starts_with(&format!("{option}/"));
}

/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
fn payload_inside_unselected_option(config: &ModConfigJson, payload: &ManualPayload) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    return config.available_options.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && !selected.contains(&option) && path_matches_option(&path, &option)
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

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
        assert!(!mod_named_in_readme_conflict("any other enb preset", &enb, &owner));

        let fusion = EnabledModFacts {
            id: "gtaiv.eflc.fusionfix-v5.1.2".to_string(),
            name: Some("FusionFix".to_string()),
            conflicts: Vec::new(),
        };
        assert!(mod_named_in_readme_conflict(
            "-latest fusionfix version with color filters and new graphic settings",
            &fusion,
            &owner
        ));
        assert!(!mod_named_in_readme_conflict("-dxvk, dxwrapper, wined3d", &fusion, &owner));

        let dxvk = EnabledModFacts {
            id: "stutter_and_low_fps_fix_dxvk_2.3_stable".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        assert!(mod_named_in_readme_conflict("-dxvk, dxwrapper", &dxvk, &owner));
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
        assert!(!mod_named_in_readme_conflict(&line, &stand_alone, &owner));
        assert!(mod_named_in_readme_conflict(&line, &german, &owner));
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
        assert!(!mod_named_in_readme_conflict(line, &first_person, &storyline));
        assert!(!mod_named_in_readme_conflict(line, &hd_cj, &storyline));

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
        assert!(!mod_named_in_readme_conflict(server_line, &local_rosa, &rosa));
        assert!(!mod_named_in_readme_conflict(server_line, &proper_fixes, &rosa));
    }

    #[test]
    fn review_gating_names_only_unapproved_risky_shapes()
    {
        assert!(shape_requires_review("direct-game-tree"));
        assert!(shape_requires_review("img-pack"));
        assert!(shape_requires_review("installer-payload"));
        assert!(!shape_requires_review("root-asi"));
        assert!(!shape_requires_review("cleo-package"));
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
        for id in ["a", "b"]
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
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let mut configs = Vec::new();
        for (id, enabled, requires) in [("a", true, r#"["b"]"#), ("b", false, "[]")]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).expect("create fixture");
            fs::write(source.join("files").join("same.cs"), id.as_bytes()).expect("write fixture");
            let config_path = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config_path.parent().expect("parent")).expect("create fixture");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":{enabled},"requires":{requires},"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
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
        fs::remove_dir_all(&root).expect("remove fixture");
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
        let missing_source = state.join("library").join("gone").join("source");
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                missing_source.display().to_string().replace('\\', "\\\\")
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
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let mut mods = Vec::new();
        for (id, requires, conflicts) in [
            ("proper_fixes_for_rosa_evolved", r#"["rosa_evolved"]"#, r#"["proper_fixes"]"#),
            ("a", r#"["=b"]"#, "[]"),
            ("b", "[]", "[]"),
        ]
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().expect("parent")).expect("create fixture");
            fs::write(
                &config,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","install_roots":[],"requires":{requires},"conflicts":{conflicts}}}"#
                ),
            )
            .expect("write fixture");
            mods.push(format!(
                r#"{{"id":"{id}","enabled":true,"load_order":100,"config":"{}"}}"#,
                config.display().to_string().replace('\\', "\\\\")
            ));
        }
        fs::write(
            state.join("profiles").join("s.json"),
            format!(r#"{{"version":1,"name":"s","mods":[{}]}}"#, mods.join(",")),
        )
        .expect("write profile");

        let report = preflight_profile(&root, "s", ForceMode::Unforced).expect("preflight runs");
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
        fs::remove_dir_all(&root).expect("remove fixture");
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
        fs::create_dir_all(root.join("source").join("framework")).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
            .expect("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).expect("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                root.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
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
        write_profile_json(&root, &profile).expect("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight");
        let warning = report
            .warnings
            .iter()
            .find(|warning| warning.contains("bootstrap root(s)"))
            .expect("bootstrap roots are warned about");
        assert!(warning.contains("bootstrap-plan p"), "{warning}");
        assert!(warning.contains("bootstrap-install m"), "{warning}");
        fs::remove_dir_all(&root).expect("remove fixture");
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
        fs::create_dir_all(source.join("files")).expect("create fixture");
        fs::write(source.join("files").join("a.cs"), b"script").expect("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config_path = state.join("mods").join("moved").join("mod.json");
        fs::create_dir_all(config_path.parent().expect("config parent"))
            .expect("create fixture");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"moved","package":"Z:/deleted/download.7z","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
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
        write_profile_json(&root, &profile).expect("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight");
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
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}

#[cfg(test)]
#[path = "preflight_tests_extra.rs"]
mod tests_extra;
