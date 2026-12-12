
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
