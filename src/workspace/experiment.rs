//! A portable record of one reproducible experiment environment.
//!
//! The record ties together what the manager already knows separately: the
//! profile's identity, the deployment engine and environment recipe, the bound
//! save set and its active revision (including runtime/emulator/input-lab
//! provenance), each mod's imported source identity, and the installed game
//! version. A digest over the canonical record makes two environments
//! comparable without shipping their files.
use super::content_identity::sha256_bytes;
use crate::prelude::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentArtifact
{
    pub(crate) provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    pub(crate) sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) emulator_context: Option<super::artifact_inspect::EmulatorContext>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) missions: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentAttempt
{
    pub(crate) revision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    pub(crate) captured_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) provider: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ExperimentResult
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) added: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) removed: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSession
{
    pub(crate) session_id: String,
    pub(crate) state: String,
    pub(crate) backend: String,
    pub(crate) save_set: String,
    pub(crate) revision: String,
    pub(crate) started_unix: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_exit_code: Option<i64>,
    #[serde(flatten)]
    pub(crate) result: ExperimentResult,
}

/// The observed execution of the environment: a managed save session, not the
/// environment specification that was requested.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentExecution
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<ExperimentSession>,
}

/// The environment inputs an experiment requests, without observations such as
/// built/stale state or a detected game-version change.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentEnvironmentInputs
{
    pub(crate) mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recipe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct ExperimentDesign
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hypothesis: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) intervention: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) independent_variables: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) controls: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) measurements: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) validity_criteria: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveSelection
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    /// Content identity of the selected revision's files, independent of the
    /// set name and revision id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<ExperimentArtifact>,
}

/// An experiment specification is what the operator asks to run: the profile,
/// the environment inputs it requires, the save revision and artifacts it names,
/// and the mod sources it expects. It is separate from the environment record
/// (observed state) and from the execution record (a session that ran).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSpecification
{
    pub(crate) version: u32,
    pub(crate) generated_unix: u64,
    pub(crate) profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile_manifest_hash: Option<String>,
    pub(crate) environment: ExperimentEnvironmentInputs,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save: Option<ExperimentSaveSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) design: Option<ExperimentDesign>,
    pub(crate) mods: Vec<ExperimentMod>,
    /// SHA-256 over the specification without this field.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentSpecificationReport
{
    pub(crate) path: String,
    pub(crate) specification: ExperimentSpecification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ExperimentOutcome
{
    Confirmed,
    Refuted,
    Inconclusive,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub(crate) struct ExperimentResults
{
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) observations: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) outcome: Option<ExperimentOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) conclusion: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<String>,
    pub(crate) recorded_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSaveSet
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_format: Option<String>,
    /// Content identity of the active revision, when one is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content_sha256: Option<String>,
    /// External artifacts linked to the active revision (hashes only; their
    /// paths stay with the owning tool).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) linked_artifacts: Vec<ExperimentArtifact>,
    /// Labelled revisions in the set, as experiment attempts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) attempts: Vec<ExperimentAttempt>,
    /// Semantic GTA SA save state for the active revision, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) save: Option<ExperimentSaveMetadata>,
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

/// The operator-authored methodology for this profile, if one was recorded.
/// The manager does not invent a hypothesis or a measurement procedure.
pub(crate) fn read_experiment_design(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<ExperimentDesign>, AppError>
{
    let path = experiment_design_path(game_root, profile_name);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    return serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| AppError::Usage(format!("invalid experiment design {}: {err}", path.display())));
}

pub(crate) fn write_experiment_design(
    game_root: &Path,
    profile_name: &str,
    design: &ExperimentDesign,
) -> Result<PathBuf, AppError>
{
    let path = experiment_design_path(game_root, profile_name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(design)
        .map_err(|err| AppError::Tool(format!("serialize experiment design: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

/// Content identity of a save revision: the files under each root, their
/// relative paths, sizes and hashes. Root labels, the set name and the revision
/// id are deliberately excluded, so independently captured identical states
/// agree.
fn save_revision_content_sha256(
    revision: &super::save_sets::SaveSetRevision,
) -> Result<String, AppError>
{
    let canonical = serde_json::json!({
        "roots": revision.roots.iter().map(|root| serde_json::json!({
            "files": root.files.iter().map(|file| serde_json::json!({
                "path": file.path,
                "sha256": file.sha256,
                "bytes": file.bytes,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize save content identity: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

pub(crate) fn read_experiment_results(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<ExperimentResults>, AppError>
{
    let path = experiment_results_path(game_root, profile_name);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    return serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| AppError::Usage(format!("invalid experiment results {}: {err}", path.display())));
}

pub(crate) fn write_experiment_results(
    game_root: &Path,
    profile_name: &str,
    results: &ExperimentResults,
) -> Result<PathBuf, AppError>
{
    let path = experiment_results_path(game_root, profile_name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut results = results.clone();
    if results.recorded_unix == 0
    {
        results.recorded_unix = unix_now();
    }
    let text = serde_json::to_string_pretty(&results)
        .map_err(|err| AppError::Tool(format!("serialize experiment results: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

fn experiment_design_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-design.json", safe_name(profile_name)));
}

fn experiment_results_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("experiments")
        .join(format!("{}-results.json", safe_name(profile_name)));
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

fn collect_experiment_execution(
    game_root: &Path,
    profile_name: &str,
) -> Option<ExperimentExecution>
{
    let session = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.profile == profile_name)
        .max_by_key(|session| session.updated_unix)?;
    return Some(ExperimentExecution {
        session: Some(ExperimentSession {
            session_id: session.session_id,
            state: session.state,
            backend: session.backend,
            save_set: session.save_set,
            revision: session.revision,
            started_unix: session.started_unix,
            updated_unix: session.updated_unix,
            game_pid: session.game.pid,
            game_exit_code: session.game.exit_code,
            result: ExperimentResult {
                revision: session.revisions.result,
                changed: session.result_diff.as_ref().map(|diff| diff.changed),
                added: session.result_diff.as_ref().map(|diff| diff.added),
                removed: session.result_diff.as_ref().map(|diff| diff.removed),
            },
        }),
    });
}

fn experiment_specification_digest(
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
fn experiment_digest(record: &ExperimentRecord) -> Result<String, AppError>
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

fn experiment_artifact_value(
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

/// Compare a saved record with the environment currently on disk.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentVerification
{
    pub(crate) path: String,
    pub(crate) profile: String,
    pub(crate) matches: bool,
    pub(crate) expected_digest: String,
    pub(crate) actual_digest: String,
    /// Human-readable identity differences; empty when the digests match.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

pub(crate) fn read_experiment_record(path: &Path) -> Result<ExperimentRecord, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment record {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment record: {err}")));
}

fn experiment_mod_map(
    record: &ExperimentRecord,
) -> BTreeMap<&str, Option<&str>>
{
    return record
        .mods
        .iter()
        .map(|entry| {
            (
                entry.id.as_str(),
                entry.source_tree_sha256.as_deref(),
            )
        })
        .collect();
}

struct RecordComparison
{
    matches: bool,
    notes: Vec<String>,
}

pub(crate) fn verify_experiment(
    game_root: &Path,
    record_path: &Path,
) -> Result<ExperimentVerification, AppError>
{
    let expected = read_experiment_record(record_path)?;
    let actual = collect_experiment_record(game_root, &expected.profile)?;
    let comparison = compare_records(&expected, &actual);
    let mut matches = comparison.matches;
    let mut notes = comparison.notes;
    // The digest covers the hashes recorded at link time, not the current
    // artifact contents. Verify the files/directories themselves as well.
    if let Some(set) = &expected.save_set
        && let Some(active) = set.active_revision.as_deref()
        && let Ok(index) = read_save_set_index(game_root, &set.name)
        && let Some(revision) = index
            .revisions
            .iter()
            .find(|revision| revision.id == active)
    {
        for artifact in &revision.linked_artifacts
        {
            let path = Path::new(&artifact.path);
            let current = if path.is_dir()
            {
                hash_tree(path).ok().map(|tree| tree.tree_sha256)
            }
            else
            {
                sha256_file(path).ok()
            };
            match current
            {
                Some(hash) if hash == artifact.sha256 =>
                {}
                Some(_) =>
                {
                    notes.push(format!(
                        "linked {} artifact changed: {}",
                        artifact.provider, artifact.path
                    ));
                    matches = false;
                }
                None =>
                {
                    notes.push(format!(
                        "linked {} artifact is missing: {}",
                        artifact.provider, artifact.path
                    ));
                    matches = false;
                }
            }
        }
    }
    return Ok(ExperimentVerification {
        path: record_path.display().to_string(),
        profile: expected.profile,
        matches,
        expected_digest: expected.digest,
        actual_digest: actual.digest,
        notes,
    });
}

pub(crate) fn compare_experiment_files(
    a_path: &Path,
    b_path: &Path,
) -> Result<ExperimentComparison, AppError>
{
    let a = read_experiment_record(a_path)?;
    let b = read_experiment_record(b_path)?;
    let comparison = compare_records(&a, &b);
    let matches = comparison.matches;
    let notes = comparison.notes;
    return Ok(ExperimentComparison {
        a: a_path.display().to_string(),
        b: b_path.display().to_string(),
        matches,
        notes,
    });
}

/// Compare two saved records without reading the current environment, for
/// cross-machine or archived experiment comparison.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentComparison
{
    pub(crate) a: String,
    pub(crate) b: String,
    pub(crate) matches: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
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

/// Write a retained experiment bundle: the specification, the environment and
/// execution record, and a manifest binding their digests and evidence. The
/// record is then independently verified, including rehashing linked artifacts.
pub(crate) fn export_experiment_bundle(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ExperimentBundleReport, AppError>
{
    let directory = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state_directory(game_root)
            .join("experiments")
            .join("bundles")
            .join(format!(
                "{}-{}",
                safe_name(profile_name),
                unix_now()
            ))
    });
    if directory.exists()
    {
        return Err(AppError::Usage(format!(
            "experiment bundle directory already exists: {}",
            directory.display()
        )));
    }
    fs::create_dir_all(&directory)?;
    let specification_path = directory.join("specification.json");
    let record_path = directory.join("record.json");
    let specification = export_experiment_specification(
        game_root,
        profile_name,
        Some(&specification_path),
    )?;
    let record = export_experiment(game_root, profile_name, Some(&record_path))?;
    let verification = verify_experiment(game_root, &record_path)?;
    let verification_matches = verification.matches;
    let verification_notes = verification.notes.clone();
    let manifest = serde_json::json!({
        "version": 1,
        "profile": specification.specification.profile,
        "generated_unix": unix_now(),
        "specification_digest": specification.specification.digest,
        "record_digest": record.record.digest,
        "save_content_sha256": record
            .record
            .save_set
            .as_ref()
            .and_then(|set| set.content_sha256.clone()),
        "semantic_save": record
            .record
            .save_set
            .as_ref()
            .and_then(|set| set.save.clone()),
        "results": record.record.results,
        "linked_artifacts": record
            .record
            .save_set
            .as_ref()
            .map(|set| {
                set.linked_artifacts
                    .iter()
                    .map(experiment_artifact_value)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        "verification": {
            "matches": verification_matches,
            "notes": verification_notes,
        },
    });
    let manifest_text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize experiment manifest: {err}")))?;
    let manifest_path = directory.join("bundle.json");
    write_text_atomic(&manifest_path, &format!("{manifest_text}\n"))?;
    let manifest_digest = sha256_file(&manifest_path)?;
    return Ok(ExperimentBundleReport {
        directory: directory.display().to_string(),
        specification: specification.path,
        record: record.path,
        manifest: manifest_path.display().to_string(),
        manifest_digest,
        matches: verification_matches,
        notes: verification_notes,
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentBundleReport
{
    pub(crate) directory: String,
    pub(crate) specification: String,
    pub(crate) record: String,
    pub(crate) manifest: String,
    pub(crate) manifest_digest: String,
    /// The just-written record was rechecked against the current environment
    /// and its linked artifacts.
    pub(crate) matches: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// The specification alone: what the experiment asks to run, without observed
/// built/stale state or a session that happens to have run.
pub(crate) fn collect_experiment_specification(
    game_root: &Path,
    profile_name: &str,
) -> Result<ExperimentSpecification, AppError>
{
    let record = collect_experiment_record(game_root, profile_name)?;
    return record
        .specification
        .ok_or_else(|| AppError::Tool("experiment specification was not collected".to_string()));
}

/// Write the specification as JSON (default: `.sa-mod-manager/experiments/`).
pub(crate) fn export_experiment_specification(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ExperimentSpecificationReport, AppError>
{
    let specification = collect_experiment_specification(game_root, profile_name)?;
    let path = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state_directory(game_root)
            .join("experiments")
            .join(format!(
                "{}-spec-{}.json",
                safe_name(profile_name),
                unix_now()
            ))
    });
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&specification)
        .map_err(|err| AppError::Tool(format!("serialize experiment specification: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(ExperimentSpecificationReport {
        path: path.display().to_string(),
        specification,
    });
}

fn compare_records(
    expected: &ExperimentRecord,
    actual: &ExperimentRecord,
) -> RecordComparison
{
    let mut notes = Vec::new();
    if expected.profile_manifest_hash != actual.profile_manifest_hash
    {
        notes.push("profile configuration differs".to_string());
    }
    if expected.environment.mode != actual.environment.mode
    {
        notes.push(format!(
            "deployment mode differs: {} vs {}",
            expected.environment.mode, actual.environment.mode
        ));
    }
    if expected.environment.recipe_sha256 != actual.environment.recipe_sha256
    {
        notes.push("environment recipe differs".to_string());
    }
    if let (Some(expected), Some(actual)) =
        (&expected.specification, &actual.specification)
        && expected.digest != actual.digest
    {
        notes.push("experiment specification differs".to_string());
    }
    if expected.results != actual.results
    {
        notes.push("experiment results or evidence differ".to_string());
    }
    if expected.environment.game_version != actual.environment.game_version
    {
        notes.push("installed game version differs".to_string());
    }
    if expected.environment.write_isolated != actual.environment.write_isolated
    {
        notes.push("environment write isolation differs".to_string());
    }
    if expected.environment.built != actual.environment.built
    {
        notes.push("environment built state differs".to_string());
    }
    if expected.environment.stale != actual.environment.stale
        || expected.environment.game_version_changed != actual.environment.game_version_changed
    {
        notes.push("environment freshness differs".to_string());
    }
    match (&expected.save_set, &actual.save_set)
    {
        (Some(left), Some(right))
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if left.name != right.name
                || left.active_revision != right.active_revision
                || left.capture_provider != right.capture_provider =>
        {
            notes.push("bound save revision or provider differs".to_string());
        }
        (Some(_), None) | (None, Some(_)) =>
        {
            notes.push("save-set binding differs".to_string());
        }
        _ =>
        {}
    }
    if let (Some(left), Some(right)) = (&expected.save_set, &actual.save_set)
    {
        if left.content_sha256 != right.content_sha256
        {
            notes.push("save revision content differs".to_string());
        }
        let artifacts = |set: &ExperimentSaveSet| {
            set.linked_artifacts
                .iter()
                .map(|artifact| {
                    format!(
                        "{}:{}:{}:{}",
                        artifact.provider,
                        artifact.format.as_deref().unwrap_or("-"),
                        artifact.sha256,
                        artifact
                            .emulator_context
                            .as_ref()
                            .map(|context| serde_json::to_string(context)
                                .unwrap_or_default())
                            .unwrap_or_default()
                    )
                })
                .collect::<BTreeSet<_>>()
        };
        if artifacts(left) != artifacts(right)
        {
            notes.push("linked save artifacts differ".to_string());
        }
    }
    let before = experiment_mod_map(expected);
    let after = experiment_mod_map(actual);
    for (id, hash) in &before
    {
        match after.get(id)
        {
            None => notes.push(format!("mod {id} is missing")),
            Some(now) if now != hash => {
                notes.push(format!("mod {id} source hash differs"));
            }
            _ =>
            {}
        }
    }
    for id in after.keys()
    {
        if !before.contains_key(id)
        {
            notes.push(format!("mod {id} is new"));
        }
    }
    return RecordComparison { matches: expected.digest == actual.digest, notes };
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the experiment under judgment is what these name.
    const SECONDS_PER_HOUR: u64 = 3600;
    const SAMPLE_MONEY: i32 = 7_500;
    const SAMPLE_MISSIONS: u32 = 9;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn records_identity_provenance_and_a_stable_digest()
    {
        let root = fixture();
        let first = collect_experiment_record(&root, "p").fixture("record");
        assert_eq!(first.profile, "p");
        assert_eq!(first.mods.len(), 1);
        assert_eq!(
            first.mods[0].source_tree_sha256.as_deref(),
            Some("sha256:probe")
        );
        assert_eq!(first.environment.mode, "native");
        assert!(first.digest.starts_with("sha256:"));
        let specification = first.specification.as_ref().fixture("specification");
        assert_eq!(specification.profile, "p");
        assert_eq!(specification.environment.mode, "native");
        assert_eq!(specification.mods.len(), 1);
        assert!(specification.digest.starts_with("sha256:"));
        let mut specification_same = specification.clone();
        specification_same.generated_unix += SECONDS_PER_HOUR;
        assert_eq!(
            experiment_specification_digest(&specification_same).fixture("spec digest"),
            specification.digest,
            "the specification digest covers inputs, not when it was written"
        );
        let mut specification_changed = specification.clone();
        specification_changed.mods[0].source_tree_sha256 =
            Some("sha256:different".to_string());
        assert_ne!(
            experiment_specification_digest(&specification_changed).fixture("spec digest"),
            specification.digest
        );
        let design = ExperimentDesign {
            hypothesis: Some("the mod does not change save money".to_string()),
            intervention: Some("complete one mission".to_string()),
            independent_variables: vec!["mod set".to_string()],
            controls: vec!["vanilla profile".to_string()],
            measurements: vec!["save money delta".to_string()],
            validity_criteria: vec!["same starting revision".to_string()],
        };
        write_experiment_design(&root, "p", &design).fixture("design");
        let with_design = collect_experiment_record(&root, "p").fixture("record");
        let designed = with_design
            .specification
            .as_ref()
            .fixture("specification")
            .design
            .as_ref()
            .fixture("design");
        assert_eq!(
            designed.hypothesis.as_deref(),
            Some("the mod does not change save money")
        );
        assert_ne!(
            with_design
                .specification
                .as_ref()
                .fixture("specification")
                .digest,
            specification.digest,
            "the design is part of the experiment specification identity"
        );
        let results = ExperimentResults {
            observations: vec!["money unchanged".to_string()],
            outcome: Some(ExperimentOutcome::Confirmed),
            conclusion: Some("the mod did not alter money".to_string()),
            evidence: vec!["save money delta was zero".to_string()],
            recorded_unix: 0,
        };
        write_experiment_results(&root, "p", &results).fixture("results");
        let with_results = collect_experiment_record(&root, "p").fixture("record");
        assert_eq!(
            with_results
                .results
                .as_ref()
                .and_then(|results| results.outcome),
            Some(ExperimentOutcome::Confirmed)
        );
        assert_eq!(
            with_results.digest, with_design.digest,
            "results are evidence, not environment identity"
        );
        let spec_export =
            export_experiment_specification(&root, "p", Some(&root.join("spec.json")))
                .fixture("export specification");
        assert!(Path::new(&spec_export.path).is_file());
        let stored_spec: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&spec_export.path).fixture("read spec"),
        )
        .fixture("valid spec json");
        assert_eq!(
            stored_spec
                .get("digest")
                .and_then(serde_json::Value::as_str),
            Some(
                with_design
                    .specification
                    .as_ref()
                    .fixture("specification")
                    .digest
                    .as_str()
            )
        );
        let mut same = first.clone();
        same.generated_unix += SECONDS_PER_HOUR;
        same.game_root = "D:\\other-install".to_string();
        same.manager_version = "9.9.9".to_string();
        assert_eq!(
            experiment_digest(&same).fixture("digest"),
            first.digest,
            "timestamps, paths and the manager version do not change identity"
        );
        let mut changed = first.clone();
        changed.mods[0].source_tree_sha256 = Some("sha256:different".to_string());
        assert_ne!(
            experiment_digest(&changed).fixture("digest"),
            first.digest,
            "a different mod source changes the digest"
        );
        let export = export_experiment(&root, "p", None).fixture("export");
        assert!(Path::new(&export.path).is_file());
        let stored: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&export.path).fixture("read export"),
        )
        .fixture("valid json");
        assert_eq!(
            stored.get("digest").and_then(serde_json::Value::as_str),
            Some(first.digest.as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn compares_two_saved_records_without_the_current_environment()
    {
        let root = fixture();
        let first = export_experiment(&root, "p", Some(&root.join("a.json")))
            .fixture("first export");
        let same = compare_experiment_files(
            Path::new(&first.path),
            Path::new(&first.path),
        )
        .fixture("compare");
        assert!(same.matches);
        assert!(same.notes.is_empty());

        fs::write(
            state_directory(&root)
                .join("library")
                .join("probe")
                .join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:changed"}"#,
        )
        .fixture("change identity");
        let second = export_experiment(&root, "p", Some(&root.join("b.json")))
            .fixture("second export");
        let changed = compare_experiment_files(
            Path::new(&first.path),
            Path::new(&second.path),
        )
        .fixture("compare");
        assert!(!changed.matches);
        assert!(
            changed
                .notes
                .iter()
                .any(|note| note.contains("probe") && note.contains("hash differs")),
            "{:?}",
            changed.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn record_includes_external_artifacts_linked_to_the_active_revision()
    {
        let root = fixture();
        let live = root.join("live-saves");
        fs::create_dir_all(&live).fixture("live saves");
            let sample_save_bytes_value =
            super::super::save_inspect::sample_save_bytes(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value,
        )
        .fixture("save file");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
            .fixture("create set");
        let revision = read_save_set_index(&root, "main")
            .fixture("index")
            .revisions[0]
            .id
            .clone();
        let recording = root.join("input-recording.json");
        fs::write(&recording, br#"{"events":[]}"#).fixture("recording");
        link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("events"),
                path: &recording,
            },
        )
        .fixture("link");
        let mut profile = load_profile_for_edit(&root, "p").fixture("profile");
        profile
            .extra
            .insert("save_set".to_string(), serde_json::json!("main"));
        write_profile_json(&root, &profile).fixture("bind");

        let export = export_experiment(&root, "p", Some(&root.join("record.json")))
            .fixture("export");
        let set = export.record.save_set.fixture("save set");
        assert_eq!(set.linked_artifacts.len(), 1);
        assert_eq!(set.linked_artifacts[0].provider, "input-lab");
        assert!(set.linked_artifacts[0].sha256.starts_with("sha256:"));
        assert!(
            set.content_sha256
                .as_deref()
                .is_some_and(|hash| hash.starts_with("sha256:")),
            "the active revision has a content identity independent of its id"
        );
        let bundle =
            export_experiment_bundle(&root, "p", Some(&root.join("bundle")))
                .fixture("bundle");
        assert!(bundle.matches, "{:?}", bundle.notes);
        assert!(Path::new(&bundle.specification).is_file());
        assert!(Path::new(&bundle.record).is_file());
        assert!(Path::new(&bundle.manifest).is_file());
        assert!(bundle.manifest_digest.starts_with("sha256:"));
        let save = set.save.fixture("semantic save metadata");
        assert_eq!(save.money, Some(i64::from(SAMPLE_MONEY)));
        assert_eq!(save.missions, Some(SAMPLE_MISSIONS));

        // An artifact edited after linking no longer matches its recorded hash;
        // verify must catch it even though the record's digest is unchanged.
        fs::write(&recording, br#"{"events":[1]}"#).fixture("edit recording");
        let verified = verify_experiment(&root, Path::new(&export.path))
            .fixture("verify");
        assert!(!verified.matches);
        assert!(
            verified
                .notes
                .iter()
                .any(|note| note.contains("artifact changed")),
            "{:?}",
            verified.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_compares_a_record_with_the_current_environment()
    {
        let root = fixture();
        let export = export_experiment(&root, "p", None).fixture("export");
        let same = verify_experiment(&root, Path::new(&export.path)).fixture("verify");
        assert!(same.matches);
        assert!(same.notes.is_empty());

        fs::write(
            state_directory(&root)
                .join("library")
                .join("probe")
                .join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:changed"}"#,
        )
        .fixture("change identity");
        let changed = verify_experiment(&root, Path::new(&export.path)).fixture("verify");
        assert!(!changed.matches);
        assert!(
            changed
                .notes
                .iter()
                .any(|note| note.contains("probe") && note.contains("hash differs")),
            "{:?}",
            changed.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-experiment-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .fixture("library source");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:probe"}"#,
        )
        .fixture("import identity");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","enabled":true,"install_roots":[]}"#,
        )
        .fixture("config");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: 0,
            config,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("profile");
        return root;
    }
}
