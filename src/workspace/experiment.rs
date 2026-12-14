//! A portable record of one reproducible experiment environment.
//!
//! The record ties together what the manager already knows separately: the
//! profile's identity, the deployment engine and environment recipe, the bound
//! save set and its active revision (including runtime/emulator/input-lab
//! provenance), each mod's imported source identity, and the installed game
//! version. A digest over the canonical record makes two environments
//! comparable without shipping their files.
use crate::prelude::*;

mod save_provenance;
mod execution;
mod specification;
mod design;
mod results;
mod digest;
mod comparison;
mod verification;
mod bundle;

pub(crate) use self::save_provenance::{ExperimentArtifact, ExperimentAttempt, ExperimentSaveMetadata, ExperimentSaveSet};
use self::save_provenance::save_revision_content_sha256;
pub(crate) use self::execution::ExperimentExecution;
use self::execution::collect_experiment_execution;
pub(crate) use self::specification::{ExperimentEnvironmentInputs, ExperimentSaveSelection, ExperimentSpecification, export_experiment_specification};
pub(crate) use self::design::{ExperimentDesign, read_experiment_design, write_experiment_design};
pub(crate) use self::results::{ExperimentResults, read_experiment_results, write_experiment_results};
use self::digest::{experiment_artifact_value, experiment_digest, experiment_specification_digest};
pub(crate) use self::comparison::compare_experiment_files;
use self::comparison::compare_records;
pub(crate) use self::verification::verify_experiment;
pub(crate) use self::bundle::export_experiment_bundle;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentEnvironment
{
    pub(crate) mode: String,
    pub(crate) built: bool,
    pub(crate) stale: bool,
    #[serde(default)]
    pub(crate) game_version_changed: bool,
    #[serde(default)]
    pub(crate) write_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recipe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentRecord
{
    pub(crate) version: u32,
    pub(crate) generated_unix: u64,
    pub(crate) manager_version: String,
    pub(crate) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile_manifest_hash: Option<String>,
    pub(crate) environment: ExperimentEnvironment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) specification: Option<ExperimentSpecification>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) execution: Option<ExperimentExecution>,
    /// Operator-recorded observations and conclusions. Evidence, not identity:
    /// excluded from the environment digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) results: Option<ExperimentResults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_set: Option<ExperimentSaveSet>,
    pub(crate) mods: Vec<ExperimentMod>,
    /// SHA-256 over the canonical record without this field.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentReport
{
    pub(crate) path: String,
    pub(crate) record: ExperimentRecord,
}

/// Build the record and its digest without writing anything.
pub(crate) fn collect_experiment_record(
    game_root: &Path,
    profile_name: &str,
) -> Result<ExperimentRecord, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mode = profile_deployment(&profile);
    let status = environment_status(game_root, profile_name)?;
    let save_set = profile_save_set(&profile).map(|name| {
        let index = read_save_set_index(game_root, &name).ok();
        let active_revision = index.as_ref().and_then(|index| index.active.clone());
        let revision = index.as_ref().and_then(|index| {
            let active = index.active.as_deref()?;
            index
                .revisions
                .iter()
                .find(|revision| revision.id == active)
        });
        let mut linked_artifacts: Vec<ExperimentArtifact> = revision
            .map(|revision| {
                revision
                    .linked_artifacts
                    .iter()
                    .map(|artifact| ExperimentArtifact {
                        provider: artifact.provider.clone(),
                        format: artifact.format.clone(),
                        sha256: artifact.sha256.clone(),
                        emulator_context: artifact.emulator_context.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        linked_artifacts.sort_by(|left, right| {
            left.provider
                .cmp(&right.provider)
                .then_with(|| left.sha256.cmp(&right.sha256))
        });
        let save = revision
            .and_then(|revision| revision.save_metadata.as_ref())
            .map(|metadata| ExperimentSaveMetadata {
                slot: metadata.slot,
                name: metadata.name.clone(),
                money: metadata.money,
                missions: metadata.missions,
            });
        let mut attempts = index
            .as_ref()
            .map(|index| {
                index
                    .revisions
                    .iter()
                    .filter(|revision| revision.label.is_some())
                    .map(|revision| ExperimentAttempt {
                        revision: revision.id.clone(),
                        label: revision.label.clone(),
                        captured_unix: revision.captured_unix,
                        provider: revision.capture_provider.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        attempts.sort_by(|left, right| {
            left.captured_unix
                .cmp(&right.captured_unix)
                .then_with(|| left.revision.cmp(&right.revision))
        });
        return ExperimentSaveSet {
            name,
            active_revision,
            capture_provider: revision.and_then(|revision| revision.capture_provider.clone()),
            capture_format: revision.and_then(|revision| revision.capture_format.clone()),
            content_sha256: revision
                .and_then(|revision| save_revision_content_sha256(revision).ok()),
            linked_artifacts,
            attempts,
            save,
        };
    });
    let mut mods = Vec::new();
    for entry in &profile.mods
    {
        let manifest_path = state_directory(game_root)
            .join("library")
            .join(safe_name(&entry.id))
            .join("import.json");
        let source_tree_sha256 = read_import_manifest(&manifest_path)
            .ok()
            .and_then(|manifest| manifest.source_tree_sha256);
        mods.push(ExperimentMod {
            id: entry.id.clone(),
            enabled: entry.enabled,
            source_tree_sha256,
        });
    }
    mods.sort_by(|left, right| left.id.cmp(&right.id));
    let manifest = status.manifest.as_ref();
    let mut record = ExperimentRecord {
        version: 1,
        generated_unix: unix_now(),
        manager_version: env!("CARGO_PKG_VERSION").to_string(),
        game_root: game_root.display().to_string(),
        adapter: discover_install_at(game_root)
            .map(|install| install.adapter.as_str().to_string()),
        profile: profile_name.to_string(),
        profile_manifest_hash: profile_manifest_hash(game_root, profile_name).ok(),
        environment: ExperimentEnvironment {
            mode: mode.as_key().to_string(),
            built: status.built,
            stale: status.stale,
            game_version_changed: status.game_version_changed,
            write_isolated: status.write_isolated,
            recipe_sha256: manifest.map(|manifest| manifest.recipe_sha256.clone()),
            game_version: manifest.and_then(|manifest| manifest.game_version.clone()),
        },
        specification: None,
        execution: collect_experiment_execution(game_root, profile_name),
        results: read_experiment_results(game_root, profile_name)?,
        save_set,
        mods,
        digest: String::new(),
    };
    let design = read_experiment_design(game_root, profile_name)?;
    let mut specification = ExperimentSpecification {
        version: 1,
        generated_unix: record.generated_unix,
        profile: record.profile.clone(),
        profile_manifest_hash: record.profile_manifest_hash.clone(),
        environment: ExperimentEnvironmentInputs {
            mode: record.environment.mode.clone(),
            recipe_sha256: record.environment.recipe_sha256.clone(),
            game_version: record.environment.game_version.clone(),
        },
        save: record.save_set.as_ref().map(|set| ExperimentSaveSelection {
            name: set.name.clone(),
            revision: set.active_revision.clone(),
            content_sha256: set.content_sha256.clone(),
            linked_artifacts: set.linked_artifacts.clone(),
        }),
        design,
        mods: record.mods.clone(),
        digest: String::new(),
    };
    specification.digest = experiment_specification_digest(&specification)?;
    record.specification = Some(specification);
    record.digest = experiment_digest(&record)?;
    return Ok(record);
}

pub(crate) fn read_experiment_record(path: &Path) -> Result<ExperimentRecord, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment record {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment record: {err}")));
}

/// Write the record as JSON (default: `.sa-mod-manager/experiments/`).
pub(crate) fn export_experiment(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ExperimentReport, AppError>
{
    let record = collect_experiment_record(game_root, profile_name)?;
    let path = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state_directory(game_root)
            .join("experiments")
            .join(format!(
                "{}-{}.json",
                safe_name(profile_name),
                unix_now()
            ))
    });
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&record)
        .map_err(|err| AppError::Tool(format!("serialize experiment record: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(ExperimentReport {
        path: path.display().to_string(),
        record,
    });
}

#[cfg(test)]
mod tests;
