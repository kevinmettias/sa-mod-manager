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
