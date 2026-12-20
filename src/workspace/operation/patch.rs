//! The propose-patch operation: proposing line/key patches for one profile target, their digests, the authorization check and the append to the profile.

use super::super::content_identity::sha256_bytes;
use super::{Path, OperationReport, AppError, normalize_path, path_from_package_root, authorization_digest, AuthorizationTarget, ErrorContext, fs, apply_line_patches, OperationProposal, OperationProposalItem, unix_now, safe_name, PackageOperation, OperationState, OperationSubject, OperationPatch, phase_name, OperationPhaseKind, OperationOutcome, write_operation, LinePatch, BTreeMap, parse_profile_patches, state_directory, sha256_file, read_operation, require_authorized_target, read_profile_json, write_profile_json};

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
    super::validate_proposed_operation(game_root, &proposal)?;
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

pub(super) fn validate_patch_operations(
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

pub(super) fn profile_document_digest(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    return sha256_file(&path);
}

pub(super) fn patch_plan_digest(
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
    let key = super::super::profile_patch::profile_patch_key(object, &patch.target);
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
    // The appended tail equals the proposal exactly, so the length matches too.
    if stored.get(previous..) != Some(patch.operations.as_slice())
    {
        return Err(AppError::Tool(format!(
            "profile `{}` did not retain the proposed patch operations",
            patch.profile
        )));
    }
    return Ok(patch.operations.len());
}
