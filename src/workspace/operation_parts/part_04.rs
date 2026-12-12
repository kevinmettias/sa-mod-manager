
/// Append an authorized patch set to the profile and verify the written
/// document contains exactly those operations at the end of the target.
pub(crate) fn apply_patch_operation(
    game_root: &Path,
    operation_id: &str,
) -> Result<usize, AppError>
{
    let operation = read_operation(game_root, operation_id)?;
    if operation.state != OperationState::Executing
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` is `{:?}`; patch execution must be started first",
            operation.state
        )));
    }
    let patch = operation.patch.as_ref().ok_or_else(|| {
        AppError::Usage(format!(
            "operation `{operation_id}` has no patch context"
        ))
    })?;
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&patch.profile)));
    let mut profile = read_profile_json(&path)?;
    let patches = profile
        .extra
        .entry("patches".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let object = patches.as_object_mut().ok_or_else(|| {
        AppError::Usage(format!(
            "profile `{}` patches must be an object",
            patch.profile
        ))
    })?;
    // The file may already be patched under another spelling; its operations
    // continue that list rather than start a second one.
    let key = super::profile_patch::profile_patch_key(object, &patch.target);
    let entry = object
        .entry(key.clone())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let array = entry.as_array_mut().ok_or_else(|| {
        AppError::Usage(format!(
            "patch target `{}` must be an array of operations",
            patch.target
        ))
    })?;
    let previous = array.len();
    array.extend(patch.operations.iter().cloned());
    parse_profile_patches(&profile.extra)?;
    write_profile_json(game_root, &profile)?;

    let reread = read_profile_json(&path)?;
    parse_profile_patches(&reread.extra)?;
    let stored = reread
        .extra
        .get("patches")
        .and_then(serde_json::Value::as_object)
        .and_then(|patches| patches.get(&key))
        .and_then(serde_json::Value::as_array);
    let Some(stored) = stored
    else
    {
        return Err(AppError::Tool(format!(
            "profile `{}` lost patch target `{}` after the write",
            patch.profile, patch.target
        )));
    };
    if stored.len() != previous + patch.operations.len()
        || stored[previous..] != patch.operations[..]
    {
        return Err(AppError::Tool(format!(
            "profile `{}` did not retain the proposed patch operations",
            patch.profile
        )));
    }
    return Ok(patch.operations.len());
}

/// Propose a permanent deployment of a package. The same analyzed plan and
/// package identity as a typed import are bound, but the package is applied to
/// the game rather than only imported.
pub(crate) fn propose_deploy_operation(
    game_root: &Path,
    package: &Path,
    include_all_options: OptionSelection,
) -> Result<OperationReport, AppError>
{
    let preview = super::import::preview_import_operation(
        package,
        game_root,
        include_all_options,
        None,
    )?;
    let profile = read_active_profile(game_root);
    let authorization = authorization_digest(AuthorizationTarget {
        kind: "propose-deploy",
        target: "deployment-package",
        profile: &profile,
        target_id: &preview.package_identity,
        target_digest: &preview.plan_digest,
    })?;
    let proposal = OperationProposal {
        plan_digest: preview.plan_digest.clone(),
        authorization_digest: authorization.clone(),
        items: vec![OperationProposalItem {
            mod_id: preview.package_id.clone(),
            from_version: None,
            to_version: "verified-package".to_string(),
            source_kind: "deploy".to_string(),
            include: true,
            dependency_of: Vec::new(),
            download_sha256: Some(preview.package_identity.clone()),
            compatibility: None,
        }],
        skipped: Vec::new(),
        items_requiring_archive: Vec::new(),
    };
    let now = unix_now();
    let id = format!("deploy-{}-{}", safe_name(&preview.package_id), now);
    let package_path = fs::canonicalize(package)
        .unwrap_or_else(|_| package.to_path_buf())
        .display()
        .to_string();
    let game_root_path = fs::canonicalize(game_root)
        .unwrap_or_else(|_| game_root.to_path_buf())
        .display()
        .to_string();
    let mut operation = PackageOperation {
        version: 1,
        id: id.clone(),
        kind: "propose-deploy".to_string(),
        state: OperationState::PendingAuthorization,
        created_unix: now,
        updated_unix: now,
        subject: OperationSubject {
            profile,
            plan_id: preview.package_identity.clone(),
            target: "deployment-package".to_string(),
        },
        import: Some(OperationImport {
            package_path,
            package_identity: preview.package_identity.clone(),
            as_id: None,
            include_all_options: include_all_options.has_all_inclusions(),
            game_root: game_root_path,
        }),
        patch: None,
        proposal: Some(proposal),
        phases: Vec::new(),
    };
    let phase_value_8 = phase_name(
        OperationPhaseKind::Inspection,
        OperationOutcome::Ok,
        format!("analyzed package `{}` for permanent deployment", preview.package_id),
        vec![format!("package identity {}", preview.package_identity)],
    );
    operation.phases.push(phase_value_8);
    let phase_value_7 = phase_name(
        OperationPhaseKind::Proposal,
        OperationOutcome::Ok,
        format!("proposed deploying {} operation(s)", preview.operations.len()),
        preview
            .operations
            .iter()
            .map(|operation| {
                format!(
                    "{} -> {} ({} file(s))",
                    operation.source_root, operation.target_root, operation.file_count
                )
            })
            .collect(),
    );
    operation.phases.push(phase_value_7);
    let phase_value_6 = phase_name(
        OperationPhaseKind::Preview,
        OperationOutcome::Ok,
        "permanent deployment plan; applying writes game files",
        preview
            .warnings
            .iter()
            .map(|warning| format!("warning: {warning}"))
            .collect(),
    );
    operation.phases.push(phase_value_6);
    let phase_value_5 = phase_name(
        OperationPhaseKind::Validation,
        OperationOutcome::Ok,
        "package identity and plan digest verified",
        Vec::new(),
    );
    operation.phases.push(phase_value_5);
    let phase_value_4 = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Pending,
        format!("authorize with digest {authorization}"),
        Vec::new(),
    );
    operation.phases.push(phase_value_4);
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

/// Check that an operation authorizes this exact permanent deployment.
pub(crate) fn require_authorized_deploy(
    game_root: &Path,
    operation_id: &str,
    package: &Path,
    include_all_options: OptionSelection,
) -> Result<PackageOperation, AppError>
{
    let operation = read_operation(game_root, operation_id)?;
    let Some(import) = operation.import.as_ref()
    else
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` has no package context"
        )));
    };
    let package_path = fs::canonicalize(package)
        .unwrap_or_else(|_| package.to_path_buf())
        .display()
        .to_string();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if import.package_path != package_path
        || import.include_all_options != include_all_options.has_all_inclusions()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || import.game_root
            != fs::canonicalize(game_root)
                .unwrap_or_else(|_| game_root.to_path_buf())
                .display()
                .to_string()
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` authorizes a different package, option selection or game root"
        )));
    }
    return require_authorized_target(
        game_root,
        operation_id,
        "deployment-package",
        &import.package_identity,
    );
}

/// Authorize the exact proposal digest. Any plan change after the proposal makes
/// this fail rather than authorizing different bytes.
pub(crate) fn authorize_operation(
    game_root: &Path,
    id: &str,
    digest: &str,
) -> Result<OperationReport, AppError>
{
    let mut operation = read_operation(game_root, id)?;
    let proposal = operation.proposal.as_ref().ok_or_else(|| {
        AppError::Usage(format!("operation `{id}` has no proposal to authorize"))
    })?;
    if normalized_digest(digest) != normalized_digest(&proposal.authorization_digest)
    {
        return Err(AppError::Usage(format!(
            "authorization digest does not match the proposal for operation `{id}`; expected {}",
            proposal.authorization_digest
        )));
    }
    if operation.state == OperationState::Authorized
    {
        return Ok(OperationReport {
            path: operation_path(game_root, id).display().to_string(),
            operation,
        });
    }
    if operation.state != OperationState::PendingAuthorization
    {
        return Err(AppError::Usage(format!(
            "operation `{id}` is `{:?}` and cannot be authorized",
            operation.state
        )));
    }
    let current_digest = current_target_digest(game_root, &operation)?;
    if current_digest != proposal.plan_digest
    {
        operation.state = OperationState::Failed;
        operation.updated_unix = unix_now();
        let phase_value_3 = phase_name(
            OperationPhaseKind::Authorization,
            OperationOutcome::Refused,
            "target changed after the proposal; authorization refused",
            vec![
                format!("proposed digest {}", proposal.plan_digest),
                format!("current digest {current_digest}"),
            ],
        );
        operation.phases.push(phase_value_3);
        write_operation(game_root, &operation)?;
        return Err(AppError::Usage(format!(
            "operation target `{}` changed after operation `{id}` was proposed; propose again",
            operation.subject.plan_id
        )));
    }
    operation.state = OperationState::Authorized;
    operation.updated_unix = unix_now();
    let authorized_phase = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Ok,
        format!("authorized digest {}", proposal.authorization_digest),
        vec![format!("plan digest {}", proposal.plan_digest)],
    );
    if let Some(pending) = operation.phases.iter_mut().rev().find(|phase| {
        phase.kind == OperationPhaseKind::Authorization
            && phase.outcome == OperationOutcome::Pending
    })
    {
        *pending = authorized_phase;
    }
    else
    {
        operation.phases.push(authorized_phase);
    }
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

fn normalized_digest(digest: &str) -> String
{
    return digest
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(digest.trim())
        .to_ascii_lowercase();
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

fn current_target_digest(
    game_root: &Path,
    operation: &PackageOperation,
) -> Result<String, AppError>
{
    let subject = &operation.subject;
    return match subject.target.as_str()
    {
        "update-plan" =>
        {
            let plan = read_update_plan(game_root, &subject.plan_id)?;
            update_plan_digest(&plan)
        }
        "update-batch" =>
        {
            let batch = list_update_batches(game_root)?
                .into_iter()
                .find(|batch| batch.batch_id == subject.plan_id)
                .ok_or_else(|| {
                    AppError::Usage(format!(
                        "update batch `{}` no longer exists",
                        subject.plan_id
                    ))
                })?;
            update_batch_digest(&batch)
        }
        "import-package" | "deployment-package" =>
        {
            let import = operation.import.as_ref().ok_or_else(|| {
                AppError::Usage(format!(
                    "operation `{}` has no import context",
                    operation.id
                ))
            })?;
            let preview = super::import::preview_import_operation(
                Path::new(&import.package_path),
                game_root,
                if import.include_all_options
                {
                    OptionSelection::IncludeAll
                }
                else
                {
                    OptionSelection::DeclaredOnly
                },
                import.as_id.as_deref(),
            )?;
            Ok(preview.plan_digest)
        }
        "profile-patch" =>
        {
            let patch = operation.patch.as_ref().ok_or_else(|| {
                AppError::Usage(format!(
                    "operation `{}` has no patch context",
                    operation.id
                ))
            })?;
            let current = profile_document_digest(game_root, &patch.profile)?;
            patch_plan_digest(&current, &patch.target, &patch.operations)
        }
        other =>
        {
            Err(AppError::Usage(format!(
                "operation target `{other}` is not supported"
            )))
        }
    };
}

fn require_authorized_target(
    game_root: &Path,
    operation_id: &str,
    target: &str,
    target_id: &str,
) -> Result<PackageOperation, AppError>
{
    let operation = read_operation(game_root, operation_id)?;
    if operation.subject.target != target || operation.subject.plan_id != target_id
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` authorizes {} `{}`, not `{target_id}`",
            operation.subject.target, operation.subject.plan_id
        )));
    }
    if operation.state != OperationState::Authorized
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` is `{:?}`; authorize it before execution",
            operation.state
        )));
    }
    let proposal = operation.proposal.as_ref().ok_or_else(|| {
        AppError::Usage(format!("operation `{operation_id}` has no proposal"))
    })?;
    let current = current_target_digest(game_root, &operation)?;
    if current != proposal.plan_digest
    {
        return Err(AppError::Usage(format!(
            "{} `{target_id}` no longer matches the authorized proposal; refusing execution",
            operation.subject.target
        )));
    }
    return Ok(operation);
}
