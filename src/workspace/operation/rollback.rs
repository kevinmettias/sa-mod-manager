//! The propose-rollback operation: proposing to roll back an update batch, its batch digest, and the authorization check.

use super::super::content_identity::sha256_bytes;
use super::{UpdateBatch, AppError, Path, OperationReport, list_update_batches, OperationProposalItem, authorization_digest, AuthorizationTarget, OperationProposal, unix_now, safe_name, PackageOperation, OperationState, OperationSubject, phase_name, OperationPhaseKind, OperationOutcome, write_operation, require_authorized_target};

/// Digest of an update batch's rollback-relevant state.
pub(crate) fn update_batch_digest(batch: &UpdateBatch) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "batch_id": batch.batch_id,
        "plan_id": batch.plan_id,
        "profile": batch.profile,
        "profile_revision": batch.profile_revision,
        "status": batch.status,
        "snapshot": batch.snapshot,
        "environment_root": batch.environment_root,
        "items": batch.items.iter().map(|item| serde_json::json!({
            "mod_id": item.mod_id,
            "from_version": item.from_version,
            "to_version": item.to_version,
            "captured_key": item.captured_key,
            "archive_sha256": item.archive_sha256,
            "status": item.status,
        })).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize update batch digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// Propose rolling back one update batch. Only items whose pre-mutation version
/// was recorded are restorable; the rest are named as unavailable.
pub(crate) fn propose_rollback_operation(
    game_root: &Path,
    batch_id: &str,
) -> Result<OperationReport, AppError>
{
    let batch = list_update_batches(game_root)?
        .into_iter()
        .find(|batch| batch.batch_id == batch_id)
        .ok_or_else(|| {
            AppError::Usage(format!("update batch `{batch_id}` does not exist"))
        })?;
    if batch.status == "rolled-back"
    {
        return Err(AppError::Usage(format!(
            "update batch `{batch_id}` is already rolled back"
        )));
    }
    let mutated = |status: &str| {
        matches!(
            status,
            "applying"
                | "applied"
                | "applied-version-write-failed"
                | "failed"
                | "rollback-failed"
                | "rollback-unavailable"
        )
    };
    let mut items = Vec::new();
    let mut unavailable = Vec::new();
    for item in &batch.items
    {
        if !mutated(&item.status)
        {
            continue;
        }
        if item.captured_key.is_none()
        {
            unavailable.push(item.mod_id.clone());
            continue;
        }
        items.push(OperationProposalItem {
            mod_id: item.mod_id.clone(),
            from_version: Some(item.to_version.clone()),
            to_version: item
                .from_version
                .clone()
                .unwrap_or_else(|| "recorded pre-update version".to_string()),
            source_kind: "rollback".to_string(),
            include: true,
            dependency_of: Vec::new(),
            download_sha256: None,
            compatibility: None,
        });
    }
    if items.is_empty()
    {
        return Err(AppError::Usage(format!(
            "update batch `{batch_id}` has no restorable item with a recorded pre-update version"
        )));
    }
    let batch_digest = update_batch_digest(&batch)?;
    let authorization = authorization_digest(AuthorizationTarget {
        kind: "propose-rollback",
        target: "update-batch",
        profile: &batch.profile,
        target_id: batch_id,
        target_digest: &batch_digest,
    })?;
    let proposal = OperationProposal {
        plan_digest: batch_digest.clone(),
        authorization_digest: authorization.clone(),
        items: items.clone(),
        skipped: unavailable
            .iter()
            .map(|id| format!("{id}: no recorded pre-mutation version"))
            .collect(),
        items_requiring_archive: Vec::new(),
    };
    super::validate_proposed_operation(game_root, &proposal)?;
    let now = unix_now();
    let id = format!("rollback-{}-{}", safe_name(batch_id), now);
    let mut operation = PackageOperation {
        version: 1,
        id: id.clone(),
        kind: "propose-rollback".to_string(),
        state: OperationState::PendingAuthorization,
        created_unix: now,
        updated_unix: now,
        subject: OperationSubject {
            profile: batch.profile.clone(),
            plan_id: batch_id.to_string(),
            target: "update-batch".to_string(),
        },
        import: None,
        patch: None,
        proposal: Some(proposal),
        phases: Vec::new(),
    };
    let phase_value_23 = phase_name(
        OperationPhaseKind::Inspection,
        OperationOutcome::Ok,
        format!("read update batch `{batch_id}` for profile `{}`", batch.profile),
        vec![
            format!("batch status {}", batch.status),
            format!("batch digest {batch_digest}"),
            format!("{} item(s) in the batch", batch.items.len()),
        ],
    );
    operation.phases.push(phase_value_23);
    let phase_value_22 = phase_name(
        OperationPhaseKind::Proposal,
        OperationOutcome::Ok,
        format!("proposed rolling back {} item(s)", items.len()),
        items
            .iter()
            .map(|item| {
                format!(
                    "{} {} -> {}",
                    item.mod_id,
                    item.from_version.as_deref().unwrap_or("?"),
                    item.to_version
                )
            })
            .collect(),
    );
    operation.phases.push(phase_value_22);
    let phase_value_21 = phase_name(
        OperationPhaseKind::Preview,
        OperationOutcome::Ok,
        "rollback restores each recorded version, then the profile snapshot",
        vec![
            format!("snapshot: {}", batch.snapshot.as_deref().unwrap_or("(none)")),
            format!(
                "environment root: {}",
                batch.environment_root.as_deref().unwrap_or("(none)")
            ),
        ],
    );
    operation.phases.push(phase_value_21);
    let phase_value_20 = phase_name(
        OperationPhaseKind::Validation,
        OperationOutcome::Ok,
        if unavailable.is_empty()
        {
            "every mutated item has a recorded restorable version".to_string()
        }
        else
        {
            format!(
                "{} mutated item(s) cannot be restored and will be reported incomplete",
                unavailable.len()
            )
        },
        unavailable
            .iter()
            .map(|id| format!("unavailable: {id}"))
            .collect(),
    );
    operation.phases.push(phase_value_20);
    let phase_value_19 = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Pending,
        format!("authorize with digest {authorization}"),
        Vec::new(),
    );
    operation.phases.push(phase_value_19);
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

/// Check that an operation authorizes this exact update batch rollback.
pub(crate) fn require_authorized_rollback(
    game_root: &Path,
    operation_id: &str,
    batch_id: &str,
) -> Result<PackageOperation, AppError>
{
    return require_authorized_target(
        game_root,
        operation_id,
        "update-batch",
        batch_id,
    );
}
