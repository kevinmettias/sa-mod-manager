use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateGcReport
{
    pub(crate) versions_removed: usize,
    pub(crate) plans_removed: usize,
    pub(crate) batches_removed: usize,
    pub(crate) bytes_freed: u64,
    pub(crate) dry_run: bool,
    pub(crate) notes: Vec<String>,
}

/// Prune captured versions (per mod) and update plans/batches, moving everything
/// to the manager trash so a decision is reversible.
pub(crate) fn prune_update_state(
    game_root: &Path,
    keep_versions: usize,
    keep_records: usize,
    dry_run: bool,
) -> Result<UpdateGcReport, AppError>
{
    ensure_state(game_root)?;
    let (versions_removed, version_bytes) =
        super::update_history::prune_versions(game_root, keep_versions, dry_run)?;
    let (plans_removed, batches_removed, record_bytes) =
        super::update_apply::prune_records(game_root, keep_records, dry_run)?;
    let mut notes = Vec::new();
    if versions_removed == 0 && plans_removed == 0 && batches_removed == 0
    {
        notes.push("nothing to prune".to_string());
    }
    return Ok(UpdateGcReport {
        versions_removed,
        plans_removed,
        batches_removed,
        bytes_freed: version_bytes + record_bytes,
        dry_run,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn prunes_versions_and_records_into_trash()
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-gc-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let source = state_directory(&root)
            .join("library")
            .join("m")
            .join("source");
        fs::create_dir_all(&source).expect("create source");
        fs::write(source.join("a.dat"), b"one").expect("write source");
        for index in 0..3
        {
            super::super::update_history::capture_current_version(
                &root,
                "m",
                &format!("capture-{index}"),
            )
            .expect("capture");
        }
        let plans = state_directory(&root).join("update").join("plans");
        let batches = state_directory(&root).join("update").join("batches");
        fs::create_dir_all(&plans).expect("create plans");
        fs::create_dir_all(&batches).expect("create batches");
        for index in 0..3
        {
            fs::write(plans.join(format!("p{index}.json")), b"{}").expect("write plan");
            fs::write(batches.join(format!("b{index}.json")), b"{}").expect("write batch");
        }
        let report = prune_update_state(&root, 1, 1, false).expect("prune");
        assert_eq!(report.versions_removed, 2);
        assert_eq!(report.plans_removed, 2);
        assert_eq!(report.batches_removed, 2);
        assert!(report.bytes_freed > 0);
        assert!(state_directory(&root).join("trash").is_dir());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
