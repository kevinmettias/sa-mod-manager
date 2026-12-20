//! The propose-update operation: proposing an update plan, its plan digest, and the authorization check `update apply` runs.

use super::super::content_identity::sha256_bytes;
use super::{UpdatePlan, AppError, Path, OperationReport, read_update_plan, OperationProposalItem, authorization_digest, AuthorizationTarget, OperationProposal, unix_now, safe_name, PackageOperation, OperationState, OperationSubject, phase_name, OperationPhaseKind, OperationOutcome, write_operation, require_authorized_target};

/// Digest of every decision-bearing field of an update plan. Recomputing it at
/// execution time detects a plan edited after it was proposed.
pub(crate) fn update_plan_digest(plan: &UpdatePlan) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "plan_id": plan.plan_id,
        "profile": plan.profile,
        "items": plan.items.iter().map(|item| serde_json::json!({
            "mod_id": item.mod_id,
            "from_version": item.from_version,
            "to_version": item.to_version,
            "source_kind": item.source_kind,
            "page_url": item.page_url,
            "include": item.include,
            "is_dependency": item.is_dependency,
            "dependency_of": item.dependency_of,
            "download_url": item.download.url,
            "download_name": item.download.name,
            "download_sha256": item.download.sha256,
            "download_size": item.download.size,
            "compatibility": item.compatibility,
        })).collect::<Vec<_>>(),
        "skipped": plan.skipped,
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize update plan digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// Propose an update operation from a reviewed plan. Nothing is executed.
pub(crate) fn propose_update_operation(
    game_root: &Path,
    plan_id: &str,
) -> Result<OperationReport, AppError>
{
    let plan = read_update_plan(game_root, plan_id)?;
    let plan_digest = update_plan_digest(&plan)?;
    let items = plan
        .items
        .iter()
        .filter(|item| item.include)
        .map(|item| OperationProposalItem {
            mod_id: item.mod_id.clone(),
            from_version: item.from_version.clone(),
            to_version: item.to_version.clone(),
            source_kind: item.source_kind.clone(),
            include: item.include,
            dependency_of: item.dependency_of.clone(),
            download_sha256: item.download.sha256.clone(),
            compatibility: item.compatibility.clone(),
        })
        .collect::<Vec<_>>();
    if items.is_empty()
    {
        return Err(AppError::Usage(format!(
            "update plan `{plan_id}` has no included items to propose"
        )));
    }
    let items_requiring_archive = items
        .iter()
        .filter(|item| {
            item.download_sha256
                .as_deref()
                .map(str::trim)
                .filter(|digest| !digest.is_empty())
                .is_none()
        })
        .map(|item| item.mod_id.clone())
        .collect::<Vec<_>>();
    let authorization_digest = authorization_digest(AuthorizationTarget {
        kind: "propose-update",
        target: "update-plan",
        profile: &plan.profile,
        target_id: plan_id,
        target_digest: &plan_digest,
    })?;
    let proposal = OperationProposal {
        plan_digest: plan_digest.clone(),
        authorization_digest: authorization_digest.clone(),
        items: items.clone(),
        skipped: plan.skipped.clone(),
        items_requiring_archive: items_requiring_archive.clone(),
    };
    super::validate_proposed_operation(game_root, &proposal)?;
    let now = unix_now();
    let id = format!(
        "update-{}-{}",
        safe_name(plan_id),
        now
    );
    let mut operation = PackageOperation {
        version: 1,
        id: id.clone(),
        kind: "propose-update".to_string(),
        state: OperationState::PendingAuthorization,
        created_unix: now,
        updated_unix: now,
        subject: OperationSubject {
            profile: plan.profile.clone(),
            plan_id: plan_id.to_string(),
            target: "update-plan".to_string(),
        },
        import: None,
        patch: None,
        proposal: Some(proposal),
        phases: Vec::new(),
    };
    let phase_value_27 = phase_name(
        OperationPhaseKind::Inspection,
        OperationOutcome::Ok,
        format!(
            "read update plan `{plan_id}` for profile `{}`",
            plan.profile
        ),
        vec![
            format!("{} item(s) in the plan", plan.items.len()),
            format!("plan digest {plan_digest}"),
        ],
    );
    operation.phases.push(phase_value_27);
    let phase_value_26 = phase_name(
        OperationPhaseKind::Proposal,
        OperationOutcome::Ok,
        format!("proposed {} package update(s)", items.len()),
        items
            .iter()
            .map(|item| {
                format!(
                    "{} {} -> {} ({}{})",
                    item.mod_id,
                    item.from_version.as_deref().unwrap_or("?"),
                    item.to_version,
                    item.source_kind,
                    item.download_sha256
                        .as_deref()
                        .map(|digest| format!(", {digest}"))
                        .unwrap_or_else(|| ", no artifact digest".to_string())
                )
            })
            .collect(),
    );
    operation.phases.push(phase_value_26);
    let phase_value_25 = phase_name(
        OperationPhaseKind::Preview,
        OperationOutcome::Ok,
        "the plan is the reviewed preview; applying uses its exact artifacts",
        plan.skipped
            .iter()
            .map(|skip| format!("skipped: {skip}"))
            .collect(),
    );
    operation.phases.push(phase_value_25);
    let validation = if items_requiring_archive.is_empty()
    {
        phase_name(
            OperationPhaseKind::Validation,
            OperationOutcome::Ok,
            "every included item names an immutable SHA-256",
            Vec::new(),
        )
    }
    else
    {
        phase_name(
            OperationPhaseKind::Validation,
            OperationOutcome::Ok,
            format!(
                "{} included item(s) have no SHA-256 and need a local archive at execution",
                items_requiring_archive.len()
            ),
            items_requiring_archive
                .iter()
                .map(|id| format!("requires archive: {id}"))
                .collect(),
        )
    };
    operation.phases.push(validation);
    let phase_value_24 = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Pending,
        format!("authorize with digest {authorization_digest}"),
        Vec::new(),
    );
    operation.phases.push(phase_value_24);
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

/// Check that an operation authorizes this exact update plan. Used by
/// `update apply` before it mutates anything.
pub(crate) fn require_authorized_update(
    game_root: &Path,
    operation_id: &str,
    plan_id: &str,
) -> Result<PackageOperation, AppError>
{
    return require_authorized_target(
        game_root,
        operation_id,
        "update-plan",
        plan_id,
    );
}
