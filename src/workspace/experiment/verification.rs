//! Verification of a saved experiment record against the environment and linked artifacts currently on disk.

use super::{Serialize, Path, AppError, read_experiment_record, collect_experiment_record, compare_records, read_save_set_index, hash_tree, sha256_file};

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
