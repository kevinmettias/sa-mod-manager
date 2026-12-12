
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
