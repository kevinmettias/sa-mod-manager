//! The propose-deploy operation: proposing a permanent deployment of a package and rechecking the authorized package and options.

use super::{Path, OptionSelection, OperationReport, AppError, read_active_profile, authorization_digest, AuthorizationTarget, OperationProposal, OperationProposalItem, unix_now, safe_name, fs, PackageOperation, OperationState, OperationSubject, OperationImport, phase_name, OperationPhaseKind, OperationOutcome, write_operation, read_operation, require_authorized_target};

/// Let package-declared executable plugins validate a proposed operation
/// before it is written for authorization.
fn validate_proposed_operation(
    game_root: &Path,
    proposal: &OperationProposal,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    let proposal_value = serde_json::to_value(proposal)
        .map_err(|err| AppError::Tool(format!("serialize operation proposal: {err}")))?;
    for plugin in &spec.plugins
    {
        if !plugin.operations.iter().any(|operation| operation == "validate_proposal")
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            "validate_proposal",
            &serde_json::json!({ "proposal": proposal_value }),
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid proposal verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the proposed operation: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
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
    let preview = super::super::import::preview_import_operation(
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
    validate_proposed_operation(game_root, &proposal)?;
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
