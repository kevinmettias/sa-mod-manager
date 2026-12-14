use crate::prelude::{
    AppError, BTreeSet, DeployEvidence, ForceMode, HashDepth, Path, SavePolicyOverrides, Serialize,
    collect_declared_requirements, collect_bootstrap_plan,
    collect_cross_kind_collisions, collect_profile_conflict_report, latest_deploy_evidence,
    profile_manifest_hash, read_deploy_history,
    suggest_step_choices,
    read_mod_config_json, read_run_outcome_for_journal, resolve_save_policy,
    state_directory, unix_now,
};

/// How many sample entries a gate finding's evidence lists.
const EVIDENCE_LIMIT: usize = 5;
/// How many leading characters a collision sample shows.
const EVIDENCE_TEXT_CHARS: usize = 12;

use crate::prelude::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH,
};
use crate::workspace::{load_profile_for_edit, preflight_profile};

/// How one completion-gate item stands, from measured evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GateStatus
{
    Ok,
    Attention,
    Blocked,
    /// The owner must validate it; the manager cannot measure it.
    Manual,
    /// Not enough evidence yet (for example, no recorded run).
    Unknown,
}

impl GateStatus
{
    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            GateStatus::Ok => "ok",
            GateStatus::Attention => "attention",
            GateStatus::Blocked => "blocked",
            GateStatus::Manual => "manual",
            GateStatus::Unknown => "unknown",
        };
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GateItem
{
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) status: GateStatus,
    pub(crate) detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct GateSummary
{
    pub(crate) ok: usize,
    pub(crate) attention: usize,
    pub(crate) blocked: usize,
    pub(crate) manual: usize,
    pub(crate) unknown: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompletionGateReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    pub(crate) generated_unix: u64,
    pub(crate) items: Vec<GateItem>,
    pub(crate) summary: GateSummary,
}

/// The per-game completion gate from the project review, measured where the
/// manager can measure it and marked manual where only the owner can decide.
pub(crate) fn collect_completion_gate(
    game_root: &Path,
    profile_name: &str,
) -> Result<CompletionGateReport, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut items = Vec::new();
    collect_inventory_items(&profile, &mut items);
    collect_corpus_item(game_root, &profile, &mut items)?;
    collect_runtime_item(game_root, profile_name, &mut items);
    collect_preflight_item(game_root, profile_name, &mut items);
    collect_dependency_item(game_root, profile_name, &mut items)?;
    collect_conflict_item(game_root, profile_name, &mut items)?;
    collect_deploy_item(game_root, profile_name, &mut items);
    collect_environment_item(
        game_root,
        profile_name,
        crate::prelude::profile_deployment(&profile),
        &mut items,
    );
    collect_save_item(game_root, profile_name, &mut items);
    collect_online_item(game_root, profile_name, &mut items)?;
    push_manual_items(&mut items);
    let summary = summarize_report(&items);
    return Ok(CompletionGateReport {
        version: 1,
        game_root: game_root.display().to_string(),
        adapter: crate::prelude::discover_install_at(game_root)
            .map(|install| install.adapter.as_str().to_string()),
        profile: profile_name.to_string(),
        generated_unix: unix_now(),
        items,
        summary,
    });
}

fn collect_inventory_items(profile: &crate::prelude::ProfileJson, items: &mut Vec<GateItem>)
{
    let enabled: Vec<&crate::prelude::ProfileModEntry> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .collect();
    let disabled = profile.mods.len().saturating_sub(enabled.len());
    let mut review_pending = 0usize;
    let mut pending: Vec<(String, String, usize, usize)> = Vec::new();
    let mut manual_steps = 0usize;
    let mut manual: Vec<(usize, String, BTreeSet<String>)> = Vec::new();
    for entry in &enabled
    {
        let Ok(config) = read_mod_config_json(&entry.config) else
        {
            continue;
        };
        if config.review.as_deref() == Some("needs-review")
        {
            review_pending += 1;
            pending.push((
                config.id.clone(),
                config.shape.clone().unwrap_or_else(|| "package".to_string()),
                config.install_roots.len(),
                config.manual_payloads.len(),
            ));
        }
        manual_steps += config.manual_payloads.len();
        if !config.manual_payloads.is_empty()
        {
            let tools = config
                .manual_payloads
                .iter()
                .map(|payload| payload.tool.clone())
                .collect();
            manual.push((config.manual_payloads.len(), config.id.clone(), tools));
        }
    }
    pending.sort_by(|left, right| left.0.cmp(&right.0));
    manual.sort_by(|left, right| {
        return right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1));
    });
    items.push(GateItem {
        id: "inventory".to_string(),
        title: "Mods inventoried and classified".to_string(),
        status: if review_pending > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} enabled, {disabled} disabled; {review_pending} awaiting review",
            enabled.len()
        ),
        evidence: pending
            .iter()
            .take(EVIDENCE_LIMIT)
            .map(|(id, shape, roots, steps)| {
                format!("awaiting review: {id} ({shape}, {roots} root(s), {steps} step(s))")
            })
            .chain(
                (pending.len() > EVIDENCE_LIMIT).then(|| {
                    format!("… {} more awaiting review", pending.len() - EVIDENCE_LIMIT)
                }),
            )
            .collect(),
    });
    items.push(GateItem {
        id: "requirements".to_string(),
        title: "Installation requirements and options represented".to_string(),
        status: if manual_steps > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!("{manual_steps} manual step(s) carried by enabled packages"),
        evidence: capped_evidence(
            manual
                .iter()
                .map(|(count, id, tools)| {
                    return format!(
                        "{id}: {count} step(s) ({})",
                        tools.iter().cloned().collect::<Vec<_>>().join(", ")
                    );
                })
                .collect(),
            EVIDENCE_LIMIT,
            "package(s) with manual steps; `mod info <id>` shows each package's steps",
        ),
    });
}

/// Runtime infrastructure is measured from the bootstrap plan: files a run
/// refuses to copy, whether they are present, and how many are missing.
/// Independently establish that the corpus of enabled sources is intact: every
/// enabled mod's extracted source must exist and match its import manifest.
/// This does not rely on preflight's structural checks.
fn collect_corpus_item(
    game_root: &Path,
    profile: &crate::prelude::ProfileJson,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let mut checked = 0usize;
    let mut drifted = Vec::new();
    let mut missing = Vec::new();
    let mut unverifiable = 0usize;
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let has_source = config
            .source_root
            .as_ref()
            .map(|source| source.is_dir())
            .unwrap_or(false)
            || config.package.is_dir();
        if !has_source
        {
            missing.push(config.id.clone());
            continue;
        }
        match crate::prelude::verify_library(game_root, &config, HashDepth::Quick)
        {
            Ok(Some(drift)) if drift.is_drifted() => drifted.push(drift.summary()),
            Ok(Some(_)) => checked += 1,
            Ok(None) => unverifiable += 1,
            Err(err) =>
            {
                drifted.push(format!("{}: could not be verified: {err}", config.id));
            }
        }
    }
    let status = if !missing.is_empty()
    {
        GateStatus::Blocked
    }
    else if !drifted.is_empty()
    {
        GateStatus::Attention
    }
    else if checked == 0 && unverifiable > 0
    {
        GateStatus::Unknown
    }
    else
    {
        GateStatus::Ok
    };
    let mut evidence = Vec::new();
    for id in missing.iter().take(EVIDENCE_LIMIT)
    {
        evidence.push(format!("missing source: {id}"));
    }
    for line in drifted.iter().take(EVIDENCE_LIMIT)
    {
        evidence.push(line.clone());
    }
    if unverifiable > 0
    {
        evidence.push(format!(
            "{unverifiable} enabled mod(s) have no recorded import manifest to verify against"
        ));
    }
    items.push(GateItem {
        id: "corpus".to_string(),
        title: "Enabled sources match their import manifests".to_string(),
        status,
        detail: format!(
            "{checked} verified clean; {} drifted; {} missing; {unverifiable} without a \
             manifest",
            drifted.len(),
            missing.len()
        ),
        evidence,
    });
    return Ok(());
}

fn collect_runtime_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let Ok(plan) = collect_bootstrap_plan(game_root, profile_name) else
    {
        items.push(GateItem {
            id: "runtime".to_string(),
            title: "Runtime infrastructure validated".to_string(),
            status: GateStatus::Unknown,
            detail: "the bootstrap plan could not be evaluated".to_string(),
            evidence: Vec::new(),
        });
        return;
    };
    let differing = plan
        .files
        .iter()
        .filter(|file| file.exists && !file.identical)
        .count();
    items.push(GateItem {
        id: "runtime".to_string(),
        title: "Runtime infrastructure validated".to_string(),
        status: if plan.missing > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} runtime file(s): {} present ({} identical, {differing} differing), {} missing",
            plan.files.len(),
            plan.present,
            plan.identical,
            plan.missing
        ),
        evidence: capped_evidence(
            plan.files
                .iter()
                .filter(|file| !file.exists)
                .map(|file| {
                    if file.installable
                    {
                        return format!(
                            "missing: {} ({}) — install with `bootstrap-install {}`",
                            file.destination, file.mod_id, file.mod_id
                        );
                    }
                    return format!("missing: {} ({})", file.destination, file.mod_id);
                })
                .collect(),
            EVIDENCE_LIMIT,
            "missing file(s); run `bootstrap-plan` for the full list",
        ),
    });
}

/// One line per undecided external-tool target: who can write it and which
/// provider the current load order would pick, so the rung carries the decision
/// rather than only its count.
/// One line per file a copy and an external-tool step both claim: the copy
/// lands first and the step overwrites it, so the owner must apply one.
fn cross_kind_evidence(
    collisions: &[crate::workspace::compat::CrossKindCollision],
    limit: usize,
) -> Vec<String>
{
    return capped_evidence(
        collisions
            .iter()
            .map(|collision| {
                format!(
                    "{} (copied: {}; step: {})",
                    collision.target,
                    collision.copies.join(", "),
                    collision.steps.join(", ")
                )
            })
            .collect(),
        limit,
        "copy/step collision(s); run `conflicts` for the full list",
    );
}

fn step_suggestion_evidence(
    suggestions: &[crate::workspace::compat::StepSuggestion],
    limit: usize,
) -> Vec<String>
{
    return capped_evidence(
        suggestions
            .iter()
            .map(|suggestion| {
                format!(
                    "{} (providers: {}) — suggested: {}",
                    suggestion.target,
                    suggestion.providers.join(", "),
                    suggestion.suggested
                )
            })
            .collect(),
        limit,
        "undecided external-tool target(s); run `step-suggest` for the full list",
    );
}

/// The first `limit` evidence lines, plus a line saying how many were left out.
/// The item's detail already counts them; a list that quietly stops at five
/// reads as if it were the whole set.
fn capped_evidence(mut entries: Vec<String>, limit: usize, more_suffix: &str) -> Vec<String>
{
    let total = entries.len();
    entries.truncate(limit);
    if total > limit
    {
        entries.push(format!("… {} more {more_suffix}", total - limit));
    }
    return entries;
}

fn collect_preflight_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let Ok(preflight) = preflight_profile(game_root, profile_name, ForceMode::Unforced) else
    {
        items.push(GateItem {
            id: "preflight".to_string(),
            title: "Preflight passes".to_string(),
            status: GateStatus::Unknown,
            detail: "preflight could not be evaluated".to_string(),
            evidence: Vec::new(),
        });
        return;
    };
    items.push(GateItem {
        id: "preflight".to_string(),
        title: "Preflight passes".to_string(),
        status: if preflight.is_blocked()
        {
            GateStatus::Blocked
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} blocker(s), {} warning(s)",
            preflight.blockers.len(),
            preflight.warnings.len()
        ),
        evidence: capped_evidence(
            preflight.blockers,
            EVIDENCE_LIMIT,
            "blocker(s); run `preflight` for the full list",
        ),
    });
}

fn collect_dependency_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let requirements = collect_declared_requirements(game_root, profile_name)?;
    let missing = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_MISSING)
        .count();
    let conflicting = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_CONFLICTING)
        .count();
    let mismatched_active = requirements
        .iter()
        .filter(|requirement| {
            requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                && requirement.provider_enabled
        })
        .count();
    // A disabled provider whose version is wrong is like an unusable imported
    // provider: worth attention, but enabling it would not help, and the run is
    // not blocked by a requirement it cannot satisfy anyway.
    let mismatched_idle = requirements
        .iter()
        .filter(|requirement| {
            requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                && !requirement.provider_enabled
        })
        .count();
    let mismatched = mismatched_active + mismatched_idle;
    let available = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_AVAILABLE)
        .count();
    let unsatisfied = missing > 0 || conflicting > 0 || mismatched_active > 0;
    let imported_but_unusable = available > 0 || mismatched_idle > 0;
    let status = if unsatisfied
    {
        GateStatus::Blocked
    }
    else if imported_but_unusable
    {
        GateStatus::Attention
    }
    else
    {
        GateStatus::Ok
    };
    items.push(GateItem {
        id: "dependencies".to_string(),
        title: "Mandatory dependencies validated".to_string(),
        status,
        detail: format!(
            "{} declared; {missing} missing, {conflicting} conflicting, {mismatched} version-mismatched, {available} imported but disabled",
            requirements.len()
        ),
        evidence: capped_evidence(
            requirements
                .iter()
                .filter(|requirement| {
                    requirement.status == DECLARED_STATUS_MISSING
                        || requirement.status == DECLARED_STATUS_CONFLICTING
                        || requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                })
                .map(|requirement| {
                    format!(
                        "{} {} `{}` ({})",
                        requirement.dependent,
                        requirement.kind,
                        requirement.dependency,
                        requirement.status
                    )
                })
                .collect(),
            EVIDENCE_LIMIT,
            "requirement(s); run `deps` for the full list",
        ),
    });
    return Ok(());
}

fn collect_conflict_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let report = collect_profile_conflict_report(game_root, profile_name)?;
    // External-tool steps write inside archives, so a profile can have no file
    // conflicts while a hundred declared targets are still undecided; the gate
    // must not call that resolved, and it names the targets and the decision
    // command rather than only a count.
    let steps = suggest_step_choices(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    // A shared target a run never copies (the game executable, a loader proxy,
    // save data) or a documentation-only file is not an unresolved overwrite:
    // neither holds the gate at attention on its own, but both stay named in
    // the detail so nothing disappears silently.
    let copyable: Vec<&crate::workspace::compat::ProfileConflict> = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_none() && !conflict.documentation)
        .collect();
    let protected = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_some())
        .count();
    let documentation = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.documentation)
        .count();
    let mut detail = if protected == 0 && documentation == 0
    {
        format!("{} conflicting target(s)", copyable.len())
    }
    else
    {
        format!(
            "{} conflicting target(s), {protected} protected, {documentation} documentation-only",
            copyable.len()
        )
    };
    if steps.shared > 0
    {
        detail.push_str(&format!(
            "; {} shared external-tool target(s), {} undecided",
            steps.shared, steps.undecided
        ));
    }
    detail.push_str("; `conflicts --diff` explains the reviewed ones");
    let files_need_review = !copyable.is_empty();
    let steps_need_review = steps.undecided > 0;
    let cross_need_review = !cross_kind.is_empty();
    let needs_review = files_need_review || steps_need_review || cross_need_review;
    if steps_need_review
    {
        detail.push_str(&format!(
            "; record each with `step-choice` or accept all with `step-suggest {profile_name} --apply`"
        ));
    }
    if !report.shadowed.is_empty()
    {
        detail.push_str(&format!(
            "; {} package(s) install no copyable file",
            report.shadowed.len()
        ));
    }
    if !cross_kind.is_empty()
    {
        detail.push_str(&format!(
            "; {} copy/step collision(s) (the step overwrites the copy)",
            cross_kind.len()
        ));
    }
    let mut evidence = capped_evidence(
        copyable
            .iter()
            .map(|conflict| conflict.target.clone())
            .collect(),
        EVIDENCE_LIMIT,
        "conflicting target(s); run `conflicts` for the full list",
    );
    let step_suggestion_evidence_value = step_suggestion_evidence(&steps.suggestions, EVIDENCE_LIMIT);
    evidence.extend(step_suggestion_evidence_value);
    let cross_kind_evidence_value = cross_kind_evidence(&cross_kind, EVIDENCE_LIMIT);
    evidence.extend(cross_kind_evidence_value);
    let capped_evidence_value = capped_evidence(
        report
            .shadowed
            .iter()
            .map(|shadowed| {
                format!(
                    "{} installs nothing: {} target(s), {} wins {}",
                    shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
                )
            })
            .collect(),
        EVIDENCE_LIMIT,
        "shadowed package(s); run `conflicts --by-mod` for the full list",
    );
    evidence.extend(capped_evidence_value);
    items.push(GateItem {
        id: "conflicts".to_string(),
        title: "File and semantic conflicts explained".to_string(),
        status: if needs_review
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail,
        evidence,
    });
    return Ok(());
}

struct DeployItemStatus
{
    status: GateStatus,
    detail: String,
    evidence: Vec<String>,
}

fn collect_deploy_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let journals = retained_journals(game_root);
    let history = read_deploy_history(game_root);
    let evidence = latest_deploy_evidence(&history, profile_name);
    let recorded_journal = evidence
        .as_ref()
        .map(|evidence| evidence.journal.clone());
    // The revision the deploy is compared with: everything a run reads when
    // the record has it, else (an older record) the profile manifest hash.
    let current_hash = match evidence.as_ref().and_then(|evidence| evidence.inputs_revision.as_ref())
    {
        // A revision recorded before launch settings were left out of it
        // still counts while it holds.
        Some(recorded) => Some(recorded.clone())
            .filter(|recorded| crate::workspace::is_profile_inputs_revision_current(game_root, profile_name, recorded))
            .or_else(|| crate::workspace::profile_inputs_revision(game_root, profile_name).ok()),
        // A hash recorded in the earlier form still counts while it holds.
        None => evidence
            .as_ref()
            .and_then(|evidence| evidence.manifest_hash.clone())
            .filter(|recorded| crate::workspace::is_profile_manifest_current(game_root, profile_name, recorded))
            .or_else(|| profile_manifest_hash(game_root, profile_name).ok()),
    };
    let last_run = evidence
        .as_ref()
        .and_then(|evidence| {
            read_run_outcome_for_journal(
                &state_directory(game_root),
                Path::new(&evidence.journal),
            )
        })
        .map(|run| run.result)
        .unwrap_or_else(|| "none recorded".to_string());
    let deploy_status = match evidence
    {
        Some(evidence) if evidence.rolled_back =>
            rolled_back_deploy_item(&evidence, current_hash.as_deref(), &last_run, journals),
        Some(evidence) =>
        {
            let name = journal_name(&evidence.journal);
            DeployItemStatus {
                status: GateStatus::Attention,
                detail: format!(
                    "deployment {name} is still materialized; last run: {last_run}; {journals} retained journal(s)"
                ),
                evidence: vec![evidence.journal],
            }
        }
        None =>
        {
            DeployItemStatus {
                status: GateStatus::Unknown,
                detail: format!(
                    "no deploy/restore history yet; last run: {last_run}; {journals} retained journal(s)"
                ),
                evidence: Vec::new(),
            }
        }
    };
    let status = deploy_status.status;
    let detail = deploy_status.detail;
    let evidence_list = deploy_status.evidence;
    // History outlives the journal it names (GC prunes old runs), so say when
    // the referenced journal is gone instead of printing a path that looks
    // actionable. The evidence still comes from the deploy history and keeps
    // its status.
    let retained = recorded_journal
        .as_deref()
        .is_some_and(|journal| is_journal_retained(game_root, journal));
    let (detail, evidence_list) = if recorded_journal.is_some() && !retained
    {
        (
            format!("{detail}; the recorded journal has since been pruned"),
            evidence_list
                .into_iter()
                .map(|path| format!("{path} (since pruned; the deploy history still records it)"))
                .collect(),
        )
    }
    else
    {
        (detail, evidence_list)
    };
    items.push(GateItem {
        id: "deploy".to_string(),
        title: "Profiles deploy and restore reliably".to_string(),
        status,
        detail,
        evidence: evidence_list,
    });
}

/// A deploy that was rolled back is good evidence only for the profile revision
/// that was deployed: a profile edited since is not validated by it.
fn rolled_back_deploy_item(
    evidence: &DeployEvidence,
    current_hash: Option<&str>,
    last_run: &str,
    journals: usize,
) -> DeployItemStatus
{
    let name = journal_name(&evidence.journal);
    let recorded = evidence
        .inputs_revision
        .as_deref()
        .or(evidence.manifest_hash.as_deref());
    let stale = matches!(
        (recorded, current_hash),
        (Some(old), Some(new)) if old != new
    );
    let status = if stale
    {
        GateStatus::Attention
    }
    else
    {
        GateStatus::Ok
    };
    let note = if stale
    {
        format!(
            ", but the profile changed since (deploy revision {} → {}); re-run prepare-run for the current profile",
            short_revision(recorded.unwrap_or("")),
            short_revision(current_hash.unwrap_or("")),
        )
    }
    else if recorded.is_some()
    {
        " (current profile revision)".to_string()
    }
    else
    {
        " (profile revision not recorded)".to_string()
    };
    return DeployItemStatus {
        status,
        detail: format!(
            "deploy and restore recorded for {name}{note}; last run: {last_run}; {journals} retained journal(s)"
        ),
        evidence: vec![evidence.journal.clone()],
    };
}

/// The isolation and recipe facts the environment gate judges.
struct EnvironmentGateFacts
{
    isolated: bool,
    stale: bool,
    has_recipe: bool,
}

/// The environment's isolation and reproducibility facts, when the profile
/// uses the environment engine. Native/VFS profiles do not need an environment.
fn environment_gate_status(facts: EnvironmentGateFacts) -> GateStatus
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !facts.isolated || facts.stale || !facts.has_recipe
    {
        return GateStatus::Attention;
    }
    return GateStatus::Ok;
}

fn collect_environment_item(
    game_root: &Path,
    profile_name: &str,
    mode: crate::prelude::DeploymentMode,
    items: &mut Vec<GateItem>,
)
{
    if mode != crate::prelude::DeploymentMode::Environment
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "Isolated environment is reproducible".to_string(),
            status: GateStatus::Ok,
            detail: format!(
                "profile uses the {} engine; no environment is required",
                mode.as_key()
            ),
            evidence: Vec::new(),
        });
        return;
    }
    let status = match crate::prelude::environment_status(game_root, profile_name)
    {
        Ok(status) => status,
        Err(err) =>
        {
            items.push(GateItem {
                id: "environment".to_string(),
                title: "Isolated environment is reproducible".to_string(),
                status: GateStatus::Attention,
                detail: format!("environment status could not be read: {err}"),
                evidence: Vec::new(),
            });
            return;
        }
    };
    if !status.built
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "Isolated environment is reproducible".to_string(),
            status: GateStatus::Attention,
            detail: "the profile uses the environment engine but no environment is built yet; Play builds one on the next launch".to_string(),
            evidence: Vec::new(),
        });
        return;
    }
    let manifest = status.manifest.as_ref();
    let recipe = manifest
        .map(|manifest| manifest.recipe_sha256.as_str())
        .unwrap_or("");
    let game_version = manifest.and_then(|manifest| manifest.game_version.clone());
    let mut notes = Vec::new();
    if status.stale
    {
        notes.push(if status.game_version_changed
        {
            "stale: the installed game version changed"
        }
        else
        {
            "stale: the profile changed"
        });
    }
    if !status.write_isolated
    {
        notes.push("base files are hardlinked (--hardlink), so this is not a write barrier");
    }
    if recipe.is_empty()
    {
        notes.push("no recipe digest (older build; rebuild to record one)");
    }
    let gate_status = environment_gate_status(EnvironmentGateFacts {
        isolated: !status.stale && status.write_isolated,
        stale: status.stale,
        has_recipe: !recipe.is_empty(),
    });
    items.push(GateItem {
        id: "environment".to_string(),
        title: "Isolated environment is reproducible".to_string(),
        status: gate_status,
        detail: format!(
            "environment built at {}; write isolation: {}; recipe: {}; game version: {}{}",
            status.environment_root,
            if status.write_isolated { "full" } else { "partial" },
            if recipe.is_empty() { "missing" } else { recipe },
            game_version.as_deref().unwrap_or("unrecorded"),
            if notes.is_empty()
            {
                String::new()
            }
            else
            {
                format!("; {}", notes.join("; "))
            }
        ),
        evidence: vec![status.environment_root.clone()],
    });
}

struct OnlinePolicyStatus
{
    status: GateStatus,
    detail: String,
}

fn collect_online_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let Some(install) = crate::prelude::discover_install_at(game_root) else
    {
        items.push(GateItem {
            id: "online".to_string(),
            title: "Online and single-player policy declared".to_string(),
            status: GateStatus::Unknown,
            detail: "no supported game was detected under the game root".to_string(),
            evidence: Vec::new(),
        });
        return Ok(());
    };
    let policy = crate::prelude::profile_online_policy(game_root, profile_name)?;
    let readiness = crate::prelude::profile_online_readiness(game_root, profile_name, policy);
    let online = online_policy_item(install.adapter, policy, readiness, profile_name);
    let mut status = online.status;
    let mut detail = online.detail;
    let mut evidence = vec![
        format!("policy: {}", policy.policy_name()),
        format!("readiness: {}", readiness.label()),
    ];
    if policy == crate::prelude::OnlinePolicy::Online
    {
        let profile = load_profile_for_edit(game_root, profile_name)?;
        let enabled = profile.mods.iter().filter(|entry| entry.enabled).count();
        let acknowledged =
            crate::prelude::is_profile_online_risk_acknowledged(game_root, profile_name);
        evidence.push(format!(
            "{enabled} enabled mod(s); online mod risk acknowledged: {acknowledged}"
        ));
        if enabled > 0 && !acknowledged
        {
            status = GateStatus::Attention;
            detail = format!(
                "{detail}; {enabled} mod(s) are enabled for online play but the risk is not \
                 acknowledged, so managed launches refuse"
            );
        }
        if let Ok(environment) =
            crate::prelude::environment_status(game_root, profile_name)
            && environment.built
        {
            evidence.push(format!(
                "environment write isolation: {}",
                environment.write_isolated
            ));
        }
    }
    items.push(GateItem {
        id: "online".to_string(),
        title: "Online and single-player policy declared".to_string(),
        status,
        detail,
        evidence,
    });
    return Ok(());
}

/// The game's online posture and the profile's declared policy. The manager
/// never bypasses anti-cheat or multiplayer restrictions: it can only say
/// whether a managed launch is substantiated as offline, and refuse when it is
/// not. An undeclared policy on an online-capable game is not safe to assume.
fn online_policy_item(
    adapter: crate::prelude::GameAdapterId,
    policy: crate::prelude::OnlinePolicy,
    readiness: crate::prelude::OnlineReadiness,
    profile_name: &str,
) -> OnlinePolicyStatus
{
    if !adapter.has_online_services()
    {
        return online_status(
            GateStatus::Ok,
            format!(
                "{} has no online services; the profile is single-player by nature",
                adapter.display_name()
            ),
        );
    }
    let verified = adapter.verified_offline_launch_arguments();
    return match policy
    {
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::VerifiedClean =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online and its environment is verified clean: no enabled \
                 mods, no bootstrap loaders, no active session and an unchanged vanilla baseline",
            )
        }
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::RiskAcknowledged =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online; the environment is not verified clean, but the \
                 owner explicitly acknowledged the online-mod risk",
            )
        }
        crate::prelude::OnlinePolicy::Online =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is declared online, but clean-environment readiness is `{}`; \
                     managed launches are refused until a clean baseline is recorded or the \
                     risk is acknowledged with `profile-online {profile_name} online --acknowledge`",
                    readiness.label()
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer if !verified.is_empty() =>
        {
            online_status(
                GateStatus::Ok,
                format!(
                    "profile is single-player; managed launches add {}",
                    verified.join(" ")
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is single-player, but {} has no verified offline launch; managed launches are refused",
                    adapter.display_name()
                ),
            )
        }
        crate::prelude::OnlinePolicy::Unspecified =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "online policy is not declared; {} has online services, so the manager cannot tell whether a managed launch is safe. Declare it with `profile-online {profile_name} single-player|online`",
                    adapter.display_name()
                ),
            )
        }
    };
}

fn online_status(status: GateStatus, detail: impl Into<String>) -> OnlinePolicyStatus
{
    return OnlinePolicyStatus { status, detail: detail.into() };
}

fn is_journal_retained(game_root: &Path, journal: &str) -> bool
{
    let path = Path::new(journal);
    if path.is_absolute()
    {
        return path.is_file();
    }
    return game_root.join(path).is_file();
}

fn journal_name(journal: &str) -> &str
{
    return journal.rsplit('/').next().unwrap_or(journal);
}

fn short_revision(hash: &str) -> &str
{
    let text = hash.strip_prefix("sha256:").unwrap_or(hash);
    return &text[..text.len().min(EVIDENCE_TEXT_CHARS)];
}

fn retained_journals(game_root: &Path) -> usize
{
    let Ok(entries) = std::fs::read_dir(state_directory(game_root).join("journals")) else
    {
        return 0;
    };
    return entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("journal"))
        .count();
}

struct SavePolicyStatus
{
    status: GateStatus,
    note: &'static str,
}

/// The install and save-root facts the save policy gate judges.
struct SaveRootFacts
{
    adapter_present: bool,
    has_save_root: bool,
}

fn collect_save_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let policy = resolve_save_policy(game_root, profile_name, &SavePolicyOverrides::default());
    let mode = match policy.mode
    {
        crate::prelude::SaveBackupMode::Off => "off",
        crate::prelude::SaveBackupMode::Snapshot => "snapshot",
        crate::prelude::SaveBackupMode::Prompt => "prompt",
    };
    // A policy alone does not protect anything: the adapter must resolve the
    // save folder the snapshots are taken from.
    let adapter_present = crate::prelude::discover_install_at(game_root).is_some();
    let save_root = policy.save_root.as_ref();
    let save_status = save_policy_status(
        policy.mode,
        SaveRootFacts {
            adapter_present,
            has_save_root: save_root.is_some(),
        },
    );
    let status = save_status.status;
    let note = save_status.note;
    let mut evidence = Vec::new();
    if let Some(root) = save_root
    {
        evidence.push(format!("save root: {}", root.display()));
    }
    evidence.push(format!("backup dir: {}", policy.backup_dir.display()));
    items.push(GateItem {
        id: "saves".to_string(),
        title: "Save protection verified".to_string(),
        status,
        detail: format!("save policy: {mode}, retention {}{note}", policy.retention),
        evidence,
    });
}

/// A policy alone does not protect anything: with a supported install the
/// adapter must resolve the save folder the snapshots are taken from.
fn save_policy_status(
    mode: crate::prelude::SaveBackupMode,
    facts: SaveRootFacts,
) -> SavePolicyStatus
{
    let adapter_present = facts.adapter_present;
    let has_save_root = facts.has_save_root;
    if mode == crate::prelude::SaveBackupMode::Off
    {
        return SavePolicyStatus { status: GateStatus::Attention, note: "; backups are disabled" };
    }
    if !adapter_present
    {
        return SavePolicyStatus { status: GateStatus::Ok, note: "" };
    }
    if !has_save_root
    {
        return SavePolicyStatus {
            status: GateStatus::Attention,
            note: "; no save root resolved, so snapshots cannot be taken (set --save-root)",
        };
    }
    return SavePolicyStatus { status: GateStatus::Ok, note: "" };
}

fn push_manual_items(items: &mut Vec<GateItem>)
{
    for (id, title, detail) in [
        (
            "sessions",
            "Representative game sessions manually validated",
            "only the owner can confirm real gameplay",
        ),
        (
            "fixtures",
            "Regression fixtures established",
            "tracked in docs/plans/stress-test.md and the smoke suite",
        ),
        (
            "unsupported",
            "Remaining unsupported functionality documented",
            "tracked in the stress-test findings and expanded-scope plans",
        ),
    ]
    {
        items.push(GateItem {
            id: id.to_string(),
            title: title.to_string(),
            status: GateStatus::Manual,
            detail: detail.to_string(),
            evidence: Vec::new(),
        });
    }
}

fn summarize_report(items: &[GateItem]) -> GateSummary
{
    let mut summary = GateSummary::default();
    for item in items
    {
        match item.status
        {
            GateStatus::Ok => summary.ok += 1,
            GateStatus::Attention => summary.attention += 1,
            GateStatus::Blocked => summary.blocked += 1,
            GateStatus::Manual => summary.manual += 1,
            GateStatus::Unknown => summary.unknown += 1,
        }
    }
    return summary;
}

/// Markdown rendering for `report gate` and the support bundle's sibling.
pub(crate) fn render_completion_gate_markdown(report: &CompletionGateReport) -> String
{
    let mut text = format!(
        "# Completion gate: {} ({})\n\nGame root: {}\n\nGenerated (unix): {}\n\n",
        report.profile,
        report.adapter.as_deref().unwrap_or("unknown adapter"),
        report.game_root,
        report.generated_unix
    );
    for item in &report.items
    {
        text.push_str(&format!(
            "- [{}] **{}** — {}\n",
            item.status.label(),
            item.title,
            item.detail
        ));
        for evidence in &item.evidence
        {
            text.push_str(&format!("  - {evidence}\n"));
        }
    }
    text.push_str(&format!(
        "\nSummary: {} ok, {} attention, {} blocked, {} manual, {} unknown\n",
        report.summary.ok,
        report.summary.attention,
        report.summary.blocked,
        report.summary.manual,
        report.summary.unknown
    ));
    return text;
}

#[cfg(test)]
mod tests
{
    use super::*;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the profile under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_SECOND_LOAD_ORDER: i32 = 200;
    const SAMPLE_RETENTION: usize = 10;
    const SAMPLE_ITEM_COUNT: usize = 14;
    const SAMPLE_MANUAL_COUNT: usize = 3;
    const SAMPLE_ENTRY_COUNT: usize = 7;
    use crate::prelude::{
        ProfileJson, ProfileModActivation, ProfileModEntry, record_deploy_event, write_profile_json,
    };
    use std::collections::BTreeMap;
    use std::env;
    use std::fs;
use crate::prelude::FixtureValue;

    #[test]
    fn online_with_mods_is_attention_until_acknowledged()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-online-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").fixture("write exe");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: root.join("missing-mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");
        crate::prelude::set_profile_online_policy(
            &root,
            "p",
            crate::prelude::OnlinePolicy::Online,
        )
        .fixture("set online");
        let mut items = Vec::new();
        collect_online_item(&root, "p", &mut items).fixture("collect");
        assert_eq!(items[0].status, GateStatus::Attention);
        assert!(items[0].detail.contains("not acknowledged"));
        crate::prelude::set_profile_online_risk_acknowledged(&root, "p", ProfileModActivation::Enabled)
            .fixture("acknowledge");
        let mut items = Vec::new();
        collect_online_item(&root, "p", &mut items).fixture("collect");
        assert_eq!(items[0].status, GateStatus::Ok);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn the_gate_independently_checks_corpus_completeness()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-corpus-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let source = root.join("sources").join("m");
        fs::create_dir_all(&source).fixture("create source");
        fs::write(source.join("payload.txt"), b"hello").fixture("write payload");
        let config_path = state_directory(&root)
            .join("mods")
            .join("m")
            .join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent"))
            .fixture("create mod dir");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": source.display().to_string(),
                "enabled": true,
                "source_root": source.display().to_string(),
                "install_roots": [{
                    "source": ".",
                    "target": "data",
                    "kind": "direct",
                    "enabled": true,
                    "optional": false
                }]
            })
            .to_string(),
        )
        .fixture("write config");
        let manifest = state_directory(&root)
            .join("library")
            .join("m")
            .join("import.json");
        fs::create_dir_all(manifest.parent().fixture("manifest parent"))
            .fixture("create library");
        fs::write(
            &manifest,
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":5}"#,
        )
        .fixture("write manifest");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_completion_gate(&root, "p").fixture("gate");
        let corpus = report
            .items
            .iter()
            .find(|item| item.id == "corpus")
            .fixture("corpus item");
        assert_eq!(corpus.status, GateStatus::Ok, "{}", corpus.detail);

        fs::write(source.join("payload.txt"), b"changed-and-longer").fixture("change source");
        let report = collect_completion_gate(&root, "p").fixture("gate");
        let corpus = report
            .items
            .iter()
            .find(|item| item.id == "corpus")
            .fixture("corpus item");
        assert_eq!(corpus.status, GateStatus::Attention);
        assert!(
            corpus
                .evidence
                .iter()
                .any(|line| line.contains("drifted") || line.contains("bytes")),
            "{:?}",
            corpus.evidence
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_protected_target_is_counted_apart_from_a_copiable_conflict()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-protected-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let mut configs = Vec::new();
        for (id, exe, shared) in
        [
            ("a", "exe-a", "one"),
            ("b", "exe-b", "two"),
        ]
        {
            let source = root.join("sources").join(id);
            fs::create_dir_all(source.join("payload")).fixture("create source");
            fs::write(source.join("payload").join("gta_sa.exe"), exe).fixture("write payload");
            fs::write(source.join("payload").join("settings.ini"), shared).fixture("write payload");
            let config_path = state_directory(&root)
                .join("mods")
                .join(id)
                .join("mod.json");
            fs::create_dir_all(config_path.parent().fixture("mod dir")).fixture("create mod dir");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write config");
            configs.push(config_path);
        }
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        for (index, (id, config)) in [("a", &configs[0]), ("b", &configs[1])]
            .into_iter()
            .enumerate()
        {
            profile.mods.push(ProfileModEntry {
                id: id.to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER + index as i32,
                config: config.clone(),
                root_overrides: BTreeMap::new(),
            });
        }
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_completion_gate(&root, "p").fixture("gate");
        let item = report
            .items
            .iter()
            .find(|item| item.id == "conflicts")
            .fixture("conflicts item");
        assert_eq!(item.status, GateStatus::Attention);
        assert!(
            item.detail.contains("1 conflicting target(s), 1 protected"),
            "{}",
            item.detail
        );
        assert!(
            item.evidence.iter().all(|line| line != "gta_sa.exe"),
            "protected targets are not evidence of an unresolved conflict: {:?}",
            item.evidence
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn the_completion_gate_measures_what_it_can_and_names_manual_items()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("source");
        fs::create_dir_all(source.join("framework")).fixture("create fixture");
        fs::create_dir_all(source.join("cleo")).fixture("create fixture");
        fs::write(source.join("cleo").join("a.cs"), b"script").fixture("write fixture");
        fs::write(source.join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"review":"needs-review","install_roots":[{{"source":"cleo","target":"CLEO","kind":"cleo","enabled":true,"optional":false}},{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}],"manual_payloads":[{{"path":"a.img","tool":"OpenIV","reason":"archive"}}],"package_metadata":[{{"source":"fabric.mod.json","format":"fabric","id":"m","version":"1.0.0","dependencies":[{{"id":"helpermod","kind":"requires","mandatory":true,"version":">=2.0"}}]}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        // An imported but disabled provider whose version cannot satisfy m's
        // requirement: a warning-level dependency item, not a blocked one.
        fs::create_dir_all(state.join("mods").join("h")).fixture("create fixture");
        fs::write(
            state.join("mods").join("h").join("mod.json"),
            r#"{"version":1,"id":"h","package":"x","enabled":false,"install_roots":[],"package_metadata":[{"source":"fabric.mod.json","format":"fabric","id":"helpermod","version":"1.0.0","dependencies":[]}]}"#,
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
            root_overrides: BTreeMap::new(),
        });
        // The gate's save-protection rung resolves the adapter's save root. Give
        // the fixture its own root so this test does not depend on whether the
        // machine running it has a GTA SA save folder.
        let save_root = root.join("save-fixture");
        fs::create_dir_all(&save_root).fixture("create save root");
        profile.extra.insert(
            "save_policy".to_string(),
            serde_json::json!({
                "mode": "snapshot",
                "retention": SAMPLE_RETENTION,
                "save_root": save_root.display().to_string()
            }),
        );
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_completion_gate(&root, "p").fixture("gate");
        assert_eq!(report.items.len(), SAMPLE_ITEM_COUNT);
        let item = |id: &str| {
            report
                .items
                .iter()
                .find(|item| item.id == id)
                .fixture("item")
        };
        assert_eq!(item("inventory").status, GateStatus::Attention);
        assert!(item("inventory")
            .evidence
            .iter()
            .any(|line| line.contains("awaiting review: m")));
        assert!(
            item("inventory")
                .evidence
                .iter()
                .any(|line| line.contains("root(s)") && line.contains("step(s)")),
            "a pending review names its shape, roots and steps: {:?}",
            item("inventory").evidence
        );
        assert_eq!(
            item("environment").status,
            GateStatus::Ok,
            "a native profile does not need an environment"
        );
        assert_eq!(item("requirements").status, GateStatus::Attention);
        assert!(
            item("requirements")
                .evidence
                .iter()
                .any(|line| line == "m: 1 step(s) (OpenIV)"),
            "the gate names who carries the manual steps: {:?}",
            item("requirements").evidence
        );
        assert_eq!(item("runtime").status, GateStatus::Attention);
        assert!(item("runtime").detail.contains("1 missing"));
        assert!(
            item("runtime")
                .evidence
                .iter()
                .any(|line| line.contains("bootstrap-install m")),
            "a missing runtime file names how to install it: {:?}",
            item("runtime").evidence
        );
        assert_eq!(item("preflight").status, GateStatus::Blocked);
        assert_eq!(item("dependencies").status, GateStatus::Attention);
        assert!(
            item("dependencies").detail.contains("1 version-mismatched"),
            "{}",
            item("dependencies").detail
        );
        assert!(
            item("dependencies")
                .evidence
                .iter()
                .any(|line| line.contains("helpermod") && line.contains("version-mismatch")),
            "the mismatched provider is named: {:?}",
            item("dependencies").evidence
        );
        assert_eq!(item("conflicts").status, GateStatus::Ok);
        assert_eq!(item("deploy").status, GateStatus::Unknown);
        assert_eq!(item("saves").status, GateStatus::Ok);
        assert_eq!(report.summary.manual, SAMPLE_MANUAL_COUNT);
        assert!(render_completion_gate_markdown(&report).contains("[blocked]"));

        record_deploy_event(&root, "prepared", "p", Path::new("a.journal"))
            .fixture("record prepared");
        record_deploy_event(&root, "rolled-back", "", Path::new("a.journal"))
            .fixture("record rollback");
        let report = collect_completion_gate(&root, "p").fixture("gate after history");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Ok);
        assert!(deploy.detail.contains("deploy and restore recorded"));
        assert!(
            deploy.detail.contains("current profile revision"),
            "evidence is tied to the revision that was deployed: {}",
            deploy.detail
        );
        assert!(
            deploy.detail.contains("recorded journal has since been pruned"),
            "a pruned journal is named as such: {}",
            deploy.detail
        );
        assert!(
            deploy.evidence.iter().all(|line| line.contains("since pruned")),
            "the evidence path says it is pruned: {:?}",
            deploy.evidence
        );
        fs::write(root.join("a.journal"), b"{}").fixture("write journal");
        let report = collect_completion_gate(&root, "p").fixture("gate with retained journal");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert!(
            !deploy.detail.contains("has since been pruned"),
            "a retained journal is not called pruned: {}",
            deploy.detail
        );

        profile.mods[0].load_order = SAMPLE_SECOND_LOAD_ORDER;
        write_profile_json(&root, &profile).fixture("change profile");
        let report = collect_completion_gate(&root, "p").fixture("gate after change");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(
            deploy.status,
            GateStatus::Attention,
            "a profile changed after its deploy is not validated by it"
        );
        assert!(deploy.detail.contains("profile changed since"), "{}", deploy.detail);

        let other = ProfileJson {
            name: "q".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &other).fixture("write other profile");
        let report = collect_completion_gate(&root, "q").fixture("gate other");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(
            deploy.status,
            GateStatus::Unknown,
            "another profile's deploy is not evidence for this one"
        );
        assert!(deploy.detail.contains("last run: none recorded"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn undecided_external_steps_are_named_with_a_suggestion()
    {
        let suggestion = crate::workspace::compat::StepSuggestion {
            target: "vehicles.rpf::common/data/vehicles.ide".to_string(),
            providers: vec!["a".to_string(), "b".to_string()],
            suggested: "b".to_string(),
        };
        let evidence = step_suggestion_evidence(&[suggestion], EVIDENCE_LIMIT);
        assert_eq!(evidence.len(), 1);
        assert!(
            evidence[0].contains("vehicles.rpf::common/data/vehicles.ide"),
            "the target is named: {evidence:?}"
        );
        assert!(
            evidence[0].contains("providers: a, b") && evidence[0].contains("suggested: b"),
            "the providers and the load-order suggestion are named: {evidence:?}"
        );
        assert_eq!(
            step_suggestion_evidence(&[], EVIDENCE_LIMIT),
            Vec::<String>::new(),
            "a decided profile adds no external-step lines"
        );
    }

    #[test]
    fn cross_kind_collisions_name_the_copier_and_the_step_writer()
    {
        let collision = crate::workspace::compat::CrossKindCollision {
            target: "enbseries.ini".to_string(),
            copies: vec!["presets".to_string()],
            steps: vec!["quantv".to_string()],
            chosen: None,
        };
        let evidence = cross_kind_evidence(&[collision], EVIDENCE_LIMIT);
        assert_eq!(evidence.len(), 1);
        assert!(evidence[0].contains("enbseries.ini"), "{evidence:?}");
        assert!(evidence[0].contains("copied: presets"), "{evidence:?}");
        assert!(evidence[0].contains("step: quantv"), "{evidence:?}");
    }

    #[test]
    fn save_protection_needs_a_resolved_save_root()
    {
        use crate::prelude::SaveBackupMode;
        assert_eq!(
            save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: true, has_save_root: true }).status,
            GateStatus::Ok
        );
        let save_status = save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: true, has_save_root: false });
        let status = save_status.status;
        let note = save_status.note;
        assert_eq!(status, GateStatus::Attention);
        assert!(note.contains("no save root"), "{note}");
        assert_eq!(
            save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: false, has_save_root: false }).status,
            GateStatus::Ok,
            "without a supported game there is no save folder to protect"
        );
        assert_eq!(
            save_policy_status(SaveBackupMode::Off, SaveRootFacts { adapter_present: true, has_save_root: true }).status,
            GateStatus::Attention
        );
    }

    #[test]
    fn the_online_item_refuses_to_assume_an_undeclared_policy()
    {
        use crate::prelude::{GameAdapterId, OnlinePolicy, OnlineReadiness};
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Unspecified,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("profile-online p"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::SinglePlayer,
            OnlineReadiness::AuthorizedOffline,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Ok);
        assert!(detail.contains("-scofflineonly"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaIv,
            OnlinePolicy::SinglePlayer,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("refused"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaSa,
            OnlinePolicy::Unspecified,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        assert_eq!(status, GateStatus::Ok, "San Andreas has no online services");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("unknown"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::VerifiedClean,
            "p",
        );
        let status = online.status;
        assert_eq!(status, GateStatus::Ok);
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::RiskAcknowledged,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Ok);
        assert!(detail.contains("acknowledged"), "{detail}");
    }

    #[test]
    fn environment_gate_requires_isolation_freshness_and_a_recipe()
    {
        assert_eq!(
            environment_gate_status(EnvironmentGateFacts { isolated: true, stale: false, has_recipe: true }),
            GateStatus::Ok
        );
        assert_eq!(
            environment_gate_status(EnvironmentGateFacts { isolated: false, stale: false, has_recipe: true }),
            GateStatus::Attention,
            "hardlinked storage is not a write barrier"
        );
        assert_eq!(
            environment_gate_status(EnvironmentGateFacts { isolated: true, stale: true, has_recipe: true }),
            GateStatus::Attention,
            "a stale environment is not reproducible"
        );
        assert_eq!(
            environment_gate_status(EnvironmentGateFacts { isolated: true, stale: false, has_recipe: false }),
            GateStatus::Attention,
            "without a recipe digest the build cannot be compared"
        );
    }

    #[test]
    fn capped_evidence_counts_what_it_leaves_out()
    {
        let entries = (1..=SAMPLE_ENTRY_COUNT).map(|entry_index| format!("entry {entry_index}")).collect();
        let capped = capped_evidence(entries, EVIDENCE_LIMIT, "entry(s)");
        assert_eq!(capped.len(), EVIDENCE_LIMIT + 1);
        assert_eq!(capped[EVIDENCE_LIMIT - 1], "entry 5");
        assert_eq!(capped[EVIDENCE_LIMIT], "… 2 more entry(s)");
        assert_eq!(
            capped_evidence(vec!["only".to_string()], EVIDENCE_LIMIT, "entry(s)"),
            vec!["only".to_string()],
            "a list shorter than the limit gains no note"
        );
    }

    #[test]
    fn a_deploy_is_not_evidence_for_a_profile_whose_skips_changed_since()
    {
        // The gate tied deploy evidence to a hash of enabled mod ids, order,
        // config paths and source trees, so a skip, a winner, an option or
        // a ModLoader priority changed after the deploy still read as the
        // current profile revision, validated by that deploy.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-revision-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");
        record_deploy_event(&root, "prepared", "p", Path::new("a.journal")).fixture("record prepared");
        record_deploy_event(&root, "rolled-back", "", Path::new("a.journal")).fixture("record rollback");
        profile.extra.insert("skip_files".to_string(), serde_json::json!(["weapon.dat"]));
        write_profile_json(&root, &profile).fixture("skip a file");

        let report = collect_completion_gate(&root, "p").fixture("gate");

        let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Attention, "{}", deploy.detail);
        assert!(deploy.detail.contains("profile changed since"), "{}", deploy.detail);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_deploy_is_still_evidence_after_a_launch_setting_changes()
    {
        // The deploy's revision hashed the profile file whole, so binding a
        // save vault or editing the launch arguments after a deploy read as
        // "profile changed since", though neither changes what deploys.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-launch-setting-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");
        record_deploy_event(&root, "prepared", "p", Path::new("a.journal")).fixture("record prepared");
        record_deploy_event(&root, "rolled-back", "", Path::new("a.journal")).fixture("record rollback");
        profile.launch_args = vec!["-windowed".to_string()];
        profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
        write_profile_json(&root, &profile).fixture("write launch settings");

        let report = collect_completion_gate(&root, "p").fixture("gate");

        let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Ok, "{}", deploy.detail);
        assert!(deploy.detail.contains("current profile revision"), "{}", deploy.detail);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
