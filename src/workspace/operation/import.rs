//! The propose-import operation: proposing a library import of a package and rechecking the authorized package, options and plan.

use super::{Path, OptionSelection, OperationReport, AppError, read_active_profile, authorization_digest, AuthorizationTarget, OperationProposal, OperationProposalItem, unix_now, safe_name, fs, PackageOperation, OperationState, OperationSubject, OperationImport, phase_name, OperationPhaseKind, OperationOutcome, write_operation, read_operation, require_authorized_target};

/// Propose importing a package into the library. The proposal binds the
/// package's content identity and the exact analyzed install plan; it does not
/// deploy to the game.
pub(crate) fn propose_import_operation(
    game_root: &Path,
    package: &Path,
    as_id: Option<&str>,
    include_all_options: OptionSelection,
) -> Result<OperationReport, AppError>
{
    let preview = super::super::import::preview_import_operation(
        package,
        game_root,
        include_all_options,
        as_id,
    )?;
    let profile = read_active_profile(game_root);
    let authorization = authorization_digest(AuthorizationTarget {
        kind: "propose-import",
        target: "import-package",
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
            source_kind: "import".to_string(),
            include: true,
            dependency_of: Vec::new(),
            download_sha256: Some(preview.package_identity.clone()),
            compatibility: None,
        }],
        skipped: Vec::new(),
        items_requiring_archive: Vec::new(),
    };
    super::validate_proposed_operation(game_root, &proposal)?;
    let now = unix_now();
    let id = format!("import-{}-{}", safe_name(&preview.package_id), now);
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
        kind: "propose-import".to_string(),
        state: OperationState::PendingAuthorization,
        created_unix: now,
        updated_unix: now,
        subject: OperationSubject {
            profile,
            plan_id: preview.package_identity.clone(),
            target: "import-package".to_string(),
        },
        import: Some(OperationImport {
            package_path: package_path.clone(),
            package_identity: preview.package_identity.clone(),
            as_id: as_id.map(str::to_string),
            include_all_options: include_all_options.has_all_inclusions(),
            game_root: game_root_path,
        }),
        patch: None,
        proposal: Some(proposal),
        phases: Vec::new(),
    };
    let phase_value_18 = phase_name(
        OperationPhaseKind::Inspection,
        OperationOutcome::Ok,
        format!(
            "analyzed package {} as `{}`",
            package_path, preview.package_id
        ),
        vec![
            format!("package identity {}", preview.package_identity),
            format!("{} planned operation(s)", preview.operations.len()),
        ],
    );
    operation.phases.push(phase_value_18);
    let phase_value_17 = phase_name(
        OperationPhaseKind::Proposal,
        OperationOutcome::Ok,
        format!("proposed importing {}", preview.package_id),
        preview
            .operations
            .iter()
            .map(|operation| {
                format!(
                    "{} -> {} ({}, {} file(s), {} byte(s){})",
                    operation.source_root,
                    operation.target_root,
                    operation.target_kind,
                    operation.file_count,
                    operation.total_bytes,
                    if operation.optional { ", optional" } else { "" }
                )
            })
            .collect(),
    );
    operation.phases.push(phase_value_17);
    let phase_value_16 = phase_name(
        OperationPhaseKind::Preview,
        OperationOutcome::Ok,
        "the analyzed plan is the preview; import does not deploy to the game",
        preview
            .warnings
            .iter()
            .map(|warning| format!("warning: {warning}"))
            .collect(),
    );
    operation.phases.push(phase_value_16);
    let phase_value_15 = phase_name(
        OperationPhaseKind::Validation,
        OperationOutcome::Ok,
        format!(
            "package identity and plan digest verified; {} option group(s) included, {} skipped",
            preview.included_options.len(),
            preview.skipped_options.len()
        ),
        preview
            .included_options
            .iter()
            .map(|option| format!("included: {option}"))
            .chain(
                preview
                    .skipped_options
                    .iter()
                    .map(|option| format!("skipped: {option}")),
            )
            .collect(),
    );
    operation.phases.push(phase_value_15);
    let phase_value_14 = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Pending,
        format!("authorize with digest {authorization}"),
        Vec::new(),
    );
    operation.phases.push(phase_value_14);
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

/// Check that an operation authorizes this exact package, options and plan.
/// The import an operation must authorize.
pub(crate) struct AuthorizedImportQuery<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) operation_id: &'a str,
    pub(crate) package: &'a Path,
    pub(crate) as_id: Option<&'a str>,
    pub(crate) include_all_options: bool,
}

pub(crate) fn require_authorized_import(
    query: AuthorizedImportQuery<'_>,
) -> Result<(PackageOperation, super::super::import::ImportOperationPreview), AppError>
{
    let AuthorizedImportQuery {
        game_root,
        operation_id,
        package,
        as_id,
        include_all_options,
    } = query;
    let operation = read_operation(game_root, operation_id)?;
    let Some(import) = operation.import.as_ref()
    else
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` has no import context"
        )));
    };
    let package_path = fs::canonicalize(package)
        .unwrap_or_else(|_| package.to_path_buf())
        .display()
        .to_string();
    let game_root_path = fs::canonicalize(game_root)
        .unwrap_or_else(|_| game_root.to_path_buf())
        .display()
        .to_string();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if import.package_path != package_path
        || import.as_id.as_deref() != as_id
        || import.include_all_options != include_all_options
        || import.game_root != game_root_path
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` authorizes a different package, id, option selection or game root"
        )));
    }
    let operation = require_authorized_target(
        game_root,
        operation_id,
        "import-package",
        &import.package_identity,
    )?;
    let preview = super::super::import::preview_import_operation(
        package,
        game_root,
        if include_all_options
        {
            OptionSelection::IncludeAll
        }
        else
        {
            OptionSelection::DeclaredOnly
        },
        as_id,
    )?;
    if preview.package_identity != import.package_identity
    {
        return Err(AppError::Usage(format!(
            "package {} changed after operation `{operation_id}` was authorized",
            package.display()
        )));
    }
    return Ok((operation, preview));
}
