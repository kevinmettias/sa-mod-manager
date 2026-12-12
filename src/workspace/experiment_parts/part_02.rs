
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
