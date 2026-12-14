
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
