//! Typed package operations for AI and storefront callers.
//!
//! An operation records the phases a consequential package action passes
//! through: inspection, proposal, preview, validation, authorization,
//! execution and verification. The proposal binds the exact update plan by a
//! content digest; authorization names that digest; execution can only begin
//! from an authorized operation whose plan is still byte-identical; and
//! verification records the terminal outcome rather than assuming success.
//!
//! This is a bounded adapter over the existing update-plan engine, not a second
//! executor: `update apply` remains the thing that mutates the library.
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
    let preview = super::import::preview_import_operation(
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
) -> Result<(PackageOperation, super::import::ImportOperationPreview), AppError>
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
    let preview = super::import::preview_import_operation(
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

/// Propose adding a validated set of line/key patches to one profile target.
pub(crate) fn propose_patch_operation(
    game_root: &Path,
    profile_name: &str,
    target: &str,
    operations: Vec<serde_json::Value>,
) -> Result<OperationReport, AppError>
{
    if operations.is_empty()
    {
        return Err(AppError::Usage(
            "patch proposal has no operations".to_string(),
        ));
    }
    let target = normalize_path(target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    path_from_package_root(&target)?;
    let parsed = validate_patch_operations(&target, &operations)?;
    let profile_digest = profile_document_digest(game_root, profile_name)?;
    let plan_digest = patch_plan_digest(&profile_digest, &target, &operations)?;
    let authorization = authorization_digest(AuthorizationTarget {
        kind: "propose-patch",
        target: "profile-patch",
        profile: profile_name,
        target_id: &target,
        target_digest: &plan_digest,
    })?;
    let mut preview_evidence = Vec::new();
    let target_path = game_root.join(&target);
    if target_path.is_file()
    {
        // Decoded exactly as a run decodes a patch target, so the preview
        // sees the same lines the run will edit.
        let bytes = fs::read(&target_path)
            .with_context(|| format!("read patch target {}", target_path.display()))?;
        let decoded = crate::parsing::decode_text_with_encoding(&bytes);
        let text = decoded.text;
        let outcome = apply_line_patches(&text, &parsed);
        preview_evidence.push(format!(
            "{} patch(es) would apply; {} would not match",
            outcome.applied,
            outcome.unmatched.len()
        ));
        preview_evidence.push(format!(
            "{} line(s) before, {} line(s) after",
            text.lines().count(),
            outcome.text.lines().count()
        ));
        preview_evidence.extend(
            outcome
                .unmatched
                .iter()
                .map(|unmatched| format!("unmatched: {unmatched}")),
        );
    }
    else
    {
        preview_evidence.push(
            "target is not present yet; a run records patch_missing and skips it"
                .to_string(),
        );
    }
    let proposal = OperationProposal {
        plan_digest: plan_digest.clone(),
        authorization_digest: authorization.clone(),
        items: vec![OperationProposalItem {
            mod_id: target.clone(),
            from_version: None,
            to_version: "profile-patch".to_string(),
            source_kind: "patch".to_string(),
            include: true,
            dependency_of: Vec::new(),
            download_sha256: None,
            compatibility: None,
        }],
        skipped: Vec::new(),
        items_requiring_archive: Vec::new(),
    };
    let now = unix_now();
    let id = format!("patch-{}-{}", safe_name(profile_name), now);
    let mut operation = PackageOperation {
        version: 1,
        id: id.clone(),
        kind: "propose-patch".to_string(),
        state: OperationState::PendingAuthorization,
        created_unix: now,
        updated_unix: now,
        subject: OperationSubject {
            profile: profile_name.to_string(),
            plan_id: target.clone(),
            target: "profile-patch".to_string(),
        },
        import: None,
        patch: Some(OperationPatch {
            profile: profile_name.to_string(),
            target: target.clone(),
            operations,
            profile_digest: profile_digest.clone(),
        }),
        proposal: Some(proposal),
        phases: Vec::new(),
    };
    let phase_value_13 = phase_name(
        OperationPhaseKind::Inspection,
        OperationOutcome::Ok,
        format!("read profile `{profile_name}` and target `{target}`"),
        Vec::new(),
    );
    operation.phases.push(phase_value_13);
    let phase_value_12 = phase_name(
        OperationPhaseKind::Proposal,
        OperationOutcome::Ok,
        format!("proposed {} patch operation(s) for `{target}`", parsed.len()),
        Vec::new(),
    );
    operation.phases.push(phase_value_12);
    let phase_value_11 = phase_name(
        OperationPhaseKind::Preview,
        OperationOutcome::Ok,
        "application preview against the current file",
        preview_evidence,
    );
    operation.phases.push(phase_value_11);
    let phase_value_10 = phase_name(
        OperationPhaseKind::Validation,
        OperationOutcome::Ok,
        "operations parse with the same engine a run uses",
        vec![format!("profile digest {profile_digest}")],
    );
    operation.phases.push(phase_value_10);
    let phase_value_9 = phase_name(
        OperationPhaseKind::Authorization,
        OperationOutcome::Pending,
        format!("authorize with digest {authorization}"),
        Vec::new(),
    );
    operation.phases.push(phase_value_9);
    let path = write_operation(game_root, &operation)?.display().to_string();
    return Ok(OperationReport { operation, path });
}

fn validate_patch_operations(
    target: &str,
    operations: &[serde_json::Value],
) -> Result<Vec<LinePatch>, AppError>
{
    let mut extra: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra.insert(
        "patches".to_string(),
        serde_json::json!({ target: operations }),
    );
    let mut parsed = parse_profile_patches(&extra)?;
    return Ok(parsed.remove(target).unwrap_or_default());
}

fn profile_document_digest(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    return sha256_file(&path);
}

fn patch_plan_digest(
    profile_digest: &str,
    target: &str,
    operations: &[serde_json::Value],
) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "profile_digest": profile_digest,
        "target": target,
        "operations": operations,
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize patch digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// Check that an operation authorizes this exact profile patch.
pub(crate) fn require_authorized_patch(
    game_root: &Path,
    operation_id: &str,
) -> Result<PackageOperation, AppError>
{
    let operation = read_operation(game_root, operation_id)?;
    let patch = operation.patch.as_ref().ok_or_else(|| {
        AppError::Usage(format!(
            "operation `{operation_id}` has no patch context"
        ))
    })?;
    return require_authorized_target(
        game_root,
        operation_id,
        "profile-patch",
        &patch.target,
    );
}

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

pub(crate) fn begin_operation_execution(
    game_root: &Path,
    operation_id: &str,
) -> Result<(), AppError>
{
    let mut operation = read_operation(game_root, operation_id)?;
    if operation.state != OperationState::Authorized
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` is `{:?}`; only an authorized operation can execute",
            operation.state
        )));
    }
    operation.state = OperationState::Executing;
    operation.updated_unix = unix_now();
    let phase_value_2 = phase_name(
        OperationPhaseKind::Execution,
        OperationOutcome::Pending,
        "execution started",
        Vec::new(),
    );
    operation.phases.push(phase_value_2);
    write_operation(game_root, &operation)?;
    return Ok(());
}

/// How an operation's execution ended.
pub(crate) struct ExecutionRecord
{
    pub(crate) failed: bool,
    pub(crate) summary: String,
    pub(crate) evidence: Vec<String>,
}

pub(crate) fn finish_operation_execution(
    game_root: &Path,
    operation_id: &str,
    record: ExecutionRecord,
) -> Result<(), AppError>
{
    let ExecutionRecord {
        failed,
        summary,
        evidence,
    } = record;
    let mut operation = read_operation(game_root, operation_id)?;
    operation.state = if failed
    {
        OperationState::Failed
    }
    else
    {
        OperationState::Executed
    };
    operation.updated_unix = unix_now();
    let execution_phase = phase_name(
        OperationPhaseKind::Execution,
        if failed
        {
            OperationOutcome::Failed
        }
        else
        {
            OperationOutcome::Ok
        },
        summary,
        evidence,
    );
    if let Some(pending) = operation.phases.iter_mut().rev().find(|phase| {
        phase.kind == OperationPhaseKind::Execution
            && phase.outcome == OperationOutcome::Pending
    })
    {
        *pending = execution_phase;
    }
    else
    {
        operation.phases.push(execution_phase);
    }
    write_operation(game_root, &operation)?;
    return Ok(());
}

/// How an operation's verification ended.
pub(crate) struct VerificationRecord
{
    pub(crate) verified: bool,
    pub(crate) summary: String,
    pub(crate) evidence: Vec<String>,
}

pub(crate) fn record_operation_verification(
    game_root: &Path,
    operation_id: &str,
    record: VerificationRecord,
) -> Result<(), AppError>
{
    let VerificationRecord {
        verified,
        summary,
        evidence,
    } = record;
    let mut operation = read_operation(game_root, operation_id)?;
    if operation.state != OperationState::Executed && operation.state != OperationState::Failed
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` has not executed; verification needs a terminal execution"
        )));
    }
    // A failed execution can only be verified as failed; it can never be
    // promoted to a verified success by the verification record.
    let verified = verified && operation.state == OperationState::Executed;
    operation.state = if verified
    {
        OperationState::Verified
    }
    else
    {
        OperationState::Failed
    };
    operation.updated_unix = unix_now();
    let phase_value = phase_name(
        OperationPhaseKind::Verification,
        if verified
        {
            OperationOutcome::Ok
        }
        else
        {
            OperationOutcome::Failed
        },
        summary,
        evidence,
    );
    operation.phases.push(phase_value);
    write_operation(game_root, &operation)?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::update_check::DownloadInfo;

    #[test]
    fn proposes_and_authorizes_a_batch_rollback()
    {
        let root = fixture();
        write_batch_fixture(&root, "batch-1");
        let report = propose_rollback_operation(&root, "batch-1").fixture("propose");
        assert_eq!(report.operation.state, OperationState::PendingAuthorization);
        assert_eq!(report.operation.subject.target, "update-batch");
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items.len(), 1);
        assert_eq!(proposal.items[0].source_kind, "rollback");
        let digest = proposal.authorization_digest.clone();
        let error = require_authorized_update(&root, &report.operation.id, "batch-1")
            .expect_err("an update permission does not authorize a rollback");
        assert!(format!("{error}").contains("update-batch"), "{error}");
        authorize_operation(&root, &report.operation.id, &digest).fixture("authorize");
        require_authorized_rollback(&root, &report.operation.id, "batch-1")
            .fixture("authorized rollback");
        // A batch changed after authorization invalidates the permission.
        write_batch_fixture(&root, "batch-1");
        let path = state_directory(&root)
            .join("update")
            .join("batches")
            .join("batch-1.json");
        let text = fs::read_to_string(&path).fixture("batch");
        let tampered = text.replace("\"applied\"", "\"failed\"");
        fs::write(&path, tampered).fixture("tamper");
        let error = require_authorized_rollback(&root, &report.operation.id, "batch-1")
            .expect_err("changed batch");
        assert!(format!("{error}").contains("no longer matches"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn write_batch_fixture(root: &Path, batch_id: &str)
    {
        let path = state_directory(root)
            .join("update")
            .join("batches")
            .join(format!("{batch_id}.json"));
        fs::create_dir_all(path.parent().fixture("batch dir")).fixture("batches");
        fs::write(
            &path,
            format!(
                r#"{{"version":1,"batch_id":"{batch_id}","plan_id":"plan-1","created_unix":1,"profile":"p","items":[{{"mod_id":"alpha","from_version":"1","to_version":"2","captured_key":"version-key","status":"applied"}}],"status":"applied","notes":[]}}"#
            ),
        )
        .fixture("batch");
    }

    #[test]
    fn proposes_and_authorizes_a_permanent_deployment()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .fixture("payload");
        let report =
            propose_deploy_operation(&game_root, &package, OptionSelection::DeclaredOnly)
                .fixture("propose");
        assert_eq!(report.operation.subject.target, "deployment-package");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        require_authorized_deploy(
            &game_root,
            &report.operation.id,
            &package,
            OptionSelection::DeclaredOnly,
        )
        .fixture("authorized deploy");
        let error = require_authorized_deploy(
            &game_root,
            &report.operation.id,
            &package,
            OptionSelection::IncludeAll,
        )
        .expect_err("option selection changed");
        assert!(format!("{error}").contains("different package"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_patch_preview_reads_the_file_line_by_line()
    {
        // The preview read the target with a one-line decoder that drops
        // every control character, newlines included: a three-line file
        // became one line, so the preview counted one line and reported a
        // line-matching patch as matching nothing.
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(game_root.join("data")).fixture("game");
        fs::write(game_root.join("data").join("test.cfg"), "a=1\r\nb=2\r\nc=3\r\n").fixture("config");
        let profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("profile");
        let operations = vec![serde_json::json!({
            "op": "replace-line",
            "match": "b=2",
            "line": "b=5"
        })];

        let report = propose_patch_operation(&game_root, "p", "data/test.cfg", operations)
            .fixture("propose patch");

        let preview = report
            .operation
            .phases
            .iter()
            .find(|phase| phase.kind == OperationPhaseKind::Preview)
            .fixture("preview phase");
        assert!(
            preview.evidence.iter().any(|line| line == "1 patch(es) would apply; 0 would not match"),
            "{:?}",
            preview.evidence
        );
        assert!(
            preview.evidence.iter().any(|line| line.starts_with("3 line(s) before")),
            "{:?}",
            preview.evidence
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_authorizes_and_applies_a_profile_patch()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(game_root.join("data")).fixture("game");
        fs::write(game_root.join("data").join("test.cfg"), "a=1\n").fixture("config");
        let profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("profile");
        let operations = vec![serde_json::json!({
            "op": "append-line",
            "line": "b=2"
        })];
        let report = propose_patch_operation(
            &game_root,
            "p",
            "data/test.cfg",
            operations.clone(),
        )
        .fixture("propose patch");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        assert!(
            report
                .operation
                .phases
                .iter()
                .any(|phase| phase.kind == OperationPhaseKind::Authorization)
        );
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        let authorized = require_authorized_patch(&game_root, &report.operation.id)
            .fixture("authorized patch");
        assert_eq!(authorized.state, OperationState::Authorized);
        begin_operation_execution(&game_root, &report.operation.id).fixture("begin");
        let applied =
            apply_patch_operation(&game_root, &report.operation.id).fixture("apply");
        assert_eq!(applied, 1);
        let stored = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("p.json"),
        )
        .fixture("profile");
        let patches = parse_profile_patches(&stored.extra).fixture("patches");
        assert_eq!(
            patches.get("data/test.cfg").map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_and_rechecks_a_library_import()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .fixture("payload");
        let report = propose_import_operation(
            &game_root,
            &package,
            Some("demo"),
            OptionSelection::DeclaredOnly,
        )
        .fixture("propose import");
        assert_eq!(report.operation.kind, "propose-import");
        assert_eq!(report.operation.subject.target, "import-package");
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items[0].mod_id, "demo");
        let digest = proposal.authorization_digest.clone();
        let error = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("other-id"),
            include_all_options: false,
        })
        .expect_err("different id is not authorized");
        assert!(format!("{error}").contains("different package"), "{error}");
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        let (operation, preview) = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("demo"),
            include_all_options: false,
        })
        .fixture("authorized import");
        assert_eq!(operation.state, OperationState::Authorized);
        assert_eq!(preview.package_id, "demo");
        assert!(preview.plan_digest.starts_with("sha256:"));

        // Changing the package after authorization invalidates the permission.
        fs::write(
            package.join("modloader").join("demo").join("new.txt"),
            b"changed",
        )
        .fixture("change package");
        let error = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("demo"),
            include_all_options: false,
        })
        .expect_err("changed package");
        assert!(
            format!("{error}").contains("no longer matches")
                || format!("{error}").contains("changed after"),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_authorizes_and_refuses_a_changed_plan()
    {
        let root = fixture();
        let report = propose_update_operation(&root, "plan-1").fixture("propose");
        assert_eq!(report.operation.state, OperationState::PendingAuthorization);
        let listed = list_operations(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, report.operation.id);
        // A damaged record is skipped instead of hiding the readable ones.
        fs::write(
            state_directory(&root)
                .join("operations")
                .join("damaged.json"),
            b"{not json",
        )
        .fixture("damaged record");
        let listed = list_operations(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, report.operation.id);
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items.len(), 1);
        assert!(proposal.items_requiring_archive.is_empty());
        let digest = proposal.authorization_digest.clone();
        let phases = report
            .operation
            .phases
            .iter()
            .map(|phase| phase.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            phases,
            vec![
                OperationPhaseKind::Inspection,
                OperationPhaseKind::Proposal,
                OperationPhaseKind::Preview,
                OperationPhaseKind::Validation,
                OperationPhaseKind::Authorization,
            ]
        );

        let wrong = authorize_operation(&root, &report.operation.id, "sha256:nope")
            .expect_err("wrong digest");
        assert!(format!("{wrong}").contains("does not match"));
        let authorized = authorize_operation(&root, &report.operation.id, &digest)
            .fixture("authorize");
        assert_eq!(authorized.operation.state, OperationState::Authorized);
        let checked = require_authorized_update(&root, &report.operation.id, "plan-1")
            .fixture("authorized plan");
        assert_eq!(checked.state, OperationState::Authorized);

        // Editing the plan after authorization invalidates the permission.
        let mut plan = read_update_plan(&root, "plan-1").fixture("plan");
        plan.items[0].download.sha256 = Some("sha256:other".to_string());
        write_update_plan(&root, &plan).fixture("tamper plan");
        let error = require_authorized_update(&root, &report.operation.id, "plan-1")
            .expect_err("tampered plan");
        assert!(format!("{error}").contains("no longer matches"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn execution_and_verification_are_recorded_as_terminal_phases()
    {
        let root = fixture();
        let report = propose_update_operation(&root, "plan-1").fixture("propose");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        authorize_operation(&root, &report.operation.id, &digest).fixture("authorize");
        begin_operation_execution(&root, &report.operation.id).fixture("begin");
        finish_operation_execution(
        &root,
        &report.operation.id,
        ExecutionRecord {
            failed: false,
            summary: "applied 1 item(s)".to_string(),
            evidence: vec!["alpha: applied".to_string()],
        },
        )
        .fixture("finish");
        record_operation_verification(
        &root,
        &report.operation.id,
        VerificationRecord {
            verified: true,
            summary: "all item(s) reached a terminal applied state".to_string(),
            evidence: vec!["alpha: applied".to_string()],
        },
        )
        .fixture("verify");
        let operation = read_operation(&root, &report.operation.id).fixture("read");
        assert_eq!(operation.state, OperationState::Verified);
        let kinds = operation
            .phases
            .iter()
            .map(|phase| phase.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                OperationPhaseKind::Inspection,
                OperationPhaseKind::Proposal,
                OperationPhaseKind::Preview,
                OperationPhaseKind::Validation,
                OperationPhaseKind::Authorization,
                OperationPhaseKind::Execution,
                OperationPhaseKind::Verification,
            ]
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-operation-{}-{}-{unique}",
            std::process::id(),
            unix_now()
        ));
        let plan = UpdatePlan {
            version: 1,
            plan_id: "plan-1".to_string(),
            created_unix: 1,
            profile: "p".to_string(),
            items: vec![UpdatePlanItem {
                mod_id: "alpha".to_string(),
                from_version: Some("1".to_string()),
                to_version: "2".to_string(),
                source_kind: "github".to_string(),
                page_url: None,
                include: true,
                is_dependency: false,
                dependency_of: Vec::new(),
                confidence: Some(1.0),
                download: DownloadInfo {
                    size: Some(SAMPLE_DOWNLOAD_SIZE),
                    url: Some("https://example.invalid/alpha.zip".to_string()),
                    name: Some("alpha.zip".to_string()),
                    sha256: Some("sha256:abc".to_string()),
                },
                compatibility: None,
            }],
            skipped: vec!["beta: no source".to_string()],
            notes: Vec::new(),
        };
        write_update_plan(&root, &plan).fixture("write plan");
        return root;
    }
}
