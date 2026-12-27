//! Canonical identity digests of experiment records and specifications.

use super::super::content_identity::sha256_bytes;
use super::{ExperimentSpecification, AppError, ExperimentRecord, ExperimentArtifact};

pub(super) fn experiment_specification_digest(
    specification: &ExperimentSpecification,
) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "profile": specification.profile,
        "profile_manifest_hash": specification.profile_manifest_hash,
        "environment": {
            "mode": specification.environment.mode,
            "recipe_sha256": specification.environment.recipe_sha256,
            "game_version": specification.environment.game_version,
        },
        "save": specification.save.as_ref().map(|save| {
            let mut value = serde_json::json!({
                "name": save.name,
                "revision": save.revision,
            });
            if let Some(content) = &save.content_sha256
            {
                value.as_object_mut().expect("object").insert(
                    "content_sha256".to_string(),
                    serde_json::json!(content),
                );
            }
            value.as_object_mut().expect("object").insert(
                "linked_artifacts".to_string(),
                serde_json::json!(save
                    .linked_artifacts
                    .iter()
                    .map(experiment_artifact_value)
                    .collect::<Vec<_>>()),
            );
            value
        }),
        "design": specification.design,
        "mods": specification.mods.iter().map(|entry| serde_json::json!({
            "id": entry.id,
            "enabled": entry.enabled,
            "source_tree_sha256": entry.source_tree_sha256,
        })).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize experiment specification: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// The digest covers only identity-bearing fields: adapter, profile manifest
/// hash, environment inputs, save provenance and mod source hashes. Timestamps,
/// machine paths and the manager version are excluded so two machines with the
/// same environment produce the same digest.
pub(super) fn experiment_digest(record: &ExperimentRecord) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "adapter": record.adapter,
        "profile_manifest_hash": record.profile_manifest_hash,
        "environment": {
            "mode": record.environment.mode,
            "built": record.environment.built,
            "stale": record.environment.stale,
            "game_version_changed": record.environment.game_version_changed,
            "write_isolated": record.environment.write_isolated,
            "recipe_sha256": record.environment.recipe_sha256,
            "game_version": record.environment.game_version,
        },
        "save_set": record.save_set.as_ref().map(|set| {
            let mut value = serde_json::json!({
                "name": set.name,
                "active_revision": set.active_revision,
                "capture_provider": set.capture_provider,
                "capture_format": set.capture_format,
            });
            // Added after the first experiment records were written; keeping
            // the key out when absent preserves their digests.
            if let Some(content) = &set.content_sha256
            {
                value.as_object_mut().expect("object").insert(
                    "content_sha256".to_string(),
                    serde_json::json!(content),
                );
            }
            if !set.linked_artifacts.is_empty()
            {
                value.as_object_mut().expect("object").insert(
                    "linked_artifacts".to_string(),
                    serde_json::json!(set
                        .linked_artifacts
                        .iter()
                        .map(experiment_artifact_value)
                        .collect::<Vec<_>>()),
                );
            }
            value
        }),
        "mods": record.mods.iter().map(|entry| serde_json::json!({
            "id": entry.id,
            "enabled": entry.enabled,
            "source_tree_sha256": entry.source_tree_sha256,
        })).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize experiment digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

pub(super) fn experiment_artifact_value(
    artifact: &ExperimentArtifact,
) -> serde_json::Value
{
    let mut value = serde_json::json!({
        "provider": artifact.provider,
        "format": artifact.format,
        "sha256": artifact.sha256,
    });
    if let Some(context) = &artifact.emulator_context
        && let Some(object) = value.as_object_mut()
    {
        object.insert("emulator_context".to_string(), serde_json::json!(context));
    }
    return value;
}
