use crate::prelude::*;

/// Fixture values: the update operation under judgment is what this names.
#[cfg(test)]
const SAMPLE_DOWNLOAD_SIZE: u64 = 10;
use super::content_identity::sha256_bytes;
#[cfg(test)]
use super::update_apply::UpdatePlanItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OperationState
{
    PendingAuthorization,
    Authorized,
    Executing,
    Executed,
    Verified,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OperationOutcome
{
    Ok,
    Pending,
    Failed,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OperationPhaseKind
{
    Inspection,
    Proposal,
    Preview,
    Validation,
    Authorization,
    Execution,
    Verification,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationPhase
{
    pub(crate) kind: OperationPhaseKind,
    pub(crate) at_unix: u64,
    pub(crate) outcome: OperationOutcome,
    pub(crate) summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationSubject
{
    pub(crate) profile: String,
    /// The update plan id for an update operation, or the batch id for a
    /// rollback operation.
    pub(crate) plan_id: String,
    /// `update-plan` or `update-batch`; records written before this field
    /// existed are update-plan operations.
    #[serde(default = "default_target")]
    pub(crate) target: String,
}

fn default_target() -> String
{
    return "update-plan".to_string();
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationProposalItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_version: Option<String>,
    pub(crate) to_version: String,
    pub(crate) source_kind: String,
    pub(crate) include: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependency_of: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) download_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) compatibility: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationProposal
{
    /// Digest of the update plan exactly as proposed.
    pub(crate) plan_digest: String,
    /// Digest authorizing execution: kind, subject and plan digest.
    pub(crate) authorization_digest: String,
    pub(crate) items: Vec<OperationProposalItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skipped: Vec<String>,
    /// Included items with no immutable SHA-256; they need a local archive at
    /// execution time or the apply step skips them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) items_requiring_archive: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationImport
{
    pub(crate) package_path: String,
    pub(crate) package_identity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) as_id: Option<String>,
    pub(crate) include_all_options: bool,
    pub(crate) game_root: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OperationPatch
{
    pub(crate) profile: String,
    pub(crate) target: String,
    pub(crate) operations: Vec<serde_json::Value>,
    /// Digest of the whole profile document when the proposal was made.
    pub(crate) profile_digest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PackageOperation
{
    pub(crate) version: u32,
    pub(crate) id: String,
    /// `propose-update`, `propose-rollback` or `propose-import`.
    pub(crate) kind: String,
    pub(crate) state: OperationState,
    pub(crate) created_unix: u64,
    pub(crate) updated_unix: u64,
    pub(crate) subject: OperationSubject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) import: Option<OperationImport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) patch: Option<OperationPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) proposal: Option<OperationProposal>,
    pub(crate) phases: Vec<OperationPhase>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct OperationReport
{
    pub(crate) operation: PackageOperation,
    pub(crate) path: String,
}

fn write_operation(game_root: &Path, operation: &PackageOperation) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(operations_root(game_root))?;
    let path = operation_path(game_root, &operation.id);
    let text = serde_json::to_string_pretty(operation)
        .map_err(|err| AppError::Tool(format!("serialize operation: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

pub(crate) fn read_operation(
    game_root: &Path,
    id: &str,
) -> Result<PackageOperation, AppError>
{
    let path = operation_path(game_root, id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read operation {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid operation {}: {err}", path.display())));
}

/// Every readable operation, newest update first. A damaged record is skipped
/// with a warning so one bad file cannot hide the others.
pub(crate) fn list_operations(game_root: &Path) -> Vec<PackageOperation>
{
    let Ok(entries) = fs::read_dir(operations_root(game_root))
    else
    {
        return Vec::new();
    };
    let mut operations = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !has_extension_equal_to(&path, "json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        match serde_json::from_str::<PackageOperation>(&text)
        {
            Ok(operation) => operations.push(operation),
            Err(err) =>
            {
                log_warn!(
                    "skipping unreadable operation record {}: {err}",
                    path.display()
                );
            }
        }
    }
    operations.sort_by(|left, right| {
        right
            .updated_unix
            .cmp(&left.updated_unix)
            .then_with(|| right.id.cmp(&left.id))
    });
    return operations;
}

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

fn authorization_digest(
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

/// What an authorization digest binds: the operation kind and target, the
/// profile, and the target's identity and digest.
struct AuthorizationTarget<'a>
{
    kind: &'a str,
    target: &'a str,
    profile: &'a str,
    target_id: &'a str,
    target_digest: &'a str,
}

fn phase_name(
    kind: OperationPhaseKind,
    outcome: OperationOutcome,
    summary: impl Into<String>,
    evidence: Vec<String>,
) -> OperationPhase
{
    return OperationPhase {
        kind,
        at_unix: unix_now(),
        outcome,
        summary: summary.into(),
        evidence,
    };
}

fn operations_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("operations");
}

fn operation_path(game_root: &Path, id: &str) -> PathBuf
{
    return operations_root(game_root).join(format!("{}.json", safe_name(id)));
}
