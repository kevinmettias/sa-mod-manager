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

mod storage;
mod authorization;
mod update;
mod rollback;
mod import;
mod patch;
mod deploy;
mod execution;
mod verification;

pub(crate) use self::storage::{read_operation, list_operations};
use self::storage::{write_operation, operation_path};
pub(crate) use self::authorization::authorize_operation;
use self::authorization::{authorization_digest, AuthorizationTarget, require_authorized_target};
pub(crate) use self::update::{update_plan_digest, propose_update_operation, require_authorized_update};
pub(crate) use self::rollback::{update_batch_digest, propose_rollback_operation, require_authorized_rollback};
pub(crate) use self::import::{propose_import_operation, AuthorizedImportQuery, require_authorized_import};
pub(crate) use self::patch::{propose_patch_operation, require_authorized_patch, apply_patch_operation};
use self::patch::{profile_document_digest, patch_plan_digest};
pub(crate) use self::deploy::{propose_deploy_operation, require_authorized_deploy};
// validate_install_plan_with_plugins is exported through workspace.rs
pub(crate) use self::execution::{begin_operation_execution, ExecutionRecord, finish_operation_execution};
pub(crate) use self::verification::{VerificationRecord, record_operation_verification};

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

/// Let package-declared executable plugins validate a proposed operation
/// before it is written for authorization.
pub(super) fn validate_proposed_operation(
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
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateProposal)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateProposal.id(),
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

/// Let package-declared executable plugins validate a direct permanent-install
/// plan before any file is copied.
pub(crate) fn validate_install_plan_with_plugins(
    game_root: &Path,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    if !spec
        .plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateProposal))
    {
        return Ok(());
    }
    let operations: Vec<serde_json::Value> = plan
        .operations
        .iter()
        .map(|operation| {
            serde_json::json!({
                "source_root": operation.source_root,
                "target_kind": operation.target_kind.to_string(),
                "target_root": operation.target_root.display().to_string(),
                "file_count": operation.file_count,
                "total_bytes": operation.total_bytes,
                "optional": operation.optional,
            })
        })
        .collect();
    let digest_source = serde_json::to_string(&operations)
        .map_err(|err| AppError::Tool(format!("serialize install plan digest: {err}")))?;
    let plan_digest = crate::workspace::sha256_bytes(digest_source.as_bytes());
    let authorization = authorization_digest(AuthorizationTarget {
        kind: "install-permanent",
        target: "deployment-package",
        profile: &plan.profile,
        target_id: &plan.package_id,
        target_digest: &plan_digest,
    })?;
    let proposal = OperationProposal {
        plan_digest,
        authorization_digest: authorization,
        items: vec![OperationProposalItem {
            mod_id: plan.package_id.clone(),
            from_version: None,
            to_version: "verified-package".to_string(),
            source_kind: "install".to_string(),
            include: true,
            dependency_of: Vec::new(),
            download_sha256: None,
            compatibility: None,
        }],
        skipped: plan.skipped_options.clone(),
        items_requiring_archive: Vec::new(),
    };
    return validate_proposed_operation(game_root, &proposal);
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

#[cfg(test)]
mod tests;
