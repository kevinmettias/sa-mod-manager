//! Comparison of two experiment records, from memory or from saved files.

use super::{Serialize, ExperimentRecord, BTreeMap, Path, AppError, read_experiment_record, ExperimentSaveSet, BTreeSet};

pub(super) fn experiment_mod_map(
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

pub(super) struct RecordComparison
{
    pub(super) matches: bool,
    pub(super) notes: Vec<String>,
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

pub(super) fn compare_records(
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
