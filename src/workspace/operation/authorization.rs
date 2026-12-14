//! The authorization digest a proposal binds, the authorize step, and the recheck of the target's current digest before execution.

use super::super::content_identity::sha256_bytes;
use super::{AppError, Path, OperationReport, read_operation, OperationState, operation_path, unix_now, phase_name, OperationPhaseKind, OperationOutcome, write_operation, PackageOperation, read_update_plan, update_plan_digest, list_update_batches, update_batch_digest, OptionSelection, profile_document_digest, patch_plan_digest};

pub(super) fn authorization_digest(
    request: AuthorizationTarget<'_>,
) -> Result<String, AppError>
{
    let AuthorizationTarget {
        kind,
        target,
        profile,
        target_id,
        target_digest,
    } = request;
    let canonical = serde_json::json!({
        "kind": kind,
        "target": target,
        "profile": profile,
        "target_id": target_id,
        "target_digest": target_digest,
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize authorization digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// What an authorization digest binds: the operation kind and target, the
/// profile, and the target's identity and digest.
pub(super) struct AuthorizationTarget<'a>
{
    pub(super) kind: &'a str,
    pub(super) target: &'a str,
    pub(super) profile: &'a str,
    pub(super) target_id: &'a str,
    pub(super) target_digest: &'a str,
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

pub(super) fn normalized_digest(digest: &str) -> String
{
    return digest
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(digest.trim())
        .to_ascii_lowercase();
}

pub(super) fn current_target_digest(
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
            let preview = super::super::import::preview_import_operation(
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

pub(super) fn require_authorized_target(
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
