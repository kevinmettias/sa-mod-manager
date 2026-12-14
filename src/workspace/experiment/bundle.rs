//! Export of a retained experiment bundle: specification, record and a manifest binding their digests and evidence.

use super::{Serialize, Path, AppError, state_directory, safe_name, unix_now, fs, export_experiment_specification, export_experiment, verify_experiment, experiment_artifact_value, write_text_atomic, sha256_file};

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
