// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A retention window is expressed in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
use std::time::{Duration, SystemTime};

/// Downloaded update artifacts are re-fetchable from the plan's URL, so old
/// ones are only kept long enough to be useful for a reapply.
const DOWNLOAD_RETENTION_DAYS: u64 = 90;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct RemovedCounts
{
    pub(crate) versions: usize,
    pub(crate) plans: usize,
    pub(crate) batches: usize,
    #[serde(default)]
    pub(crate) downloads: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateGcReport
{
    #[serde(flatten)]
    pub(crate) removed: RemovedCounts,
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
    dry_run: DryRun,
) -> Result<UpdateGcReport, AppError>
{
    let dry_run_mode = dry_run;
    let dry_run = dry_run.is_check();
    ensure_state(game_root)?;
    let (versions_removed, version_bytes) =
        super::update_history::prune_versions(game_root, keep_versions, dry_run_mode)?;
    let (plans_removed, batches_removed, record_bytes) =
        super::update_apply::prune_records(game_root, keep_records, dry_run_mode)?;
    let (downloads_removed, download_bytes) = prune_downloads(game_root, dry_run_mode)?;
    let mut notes = Vec::new();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if versions_removed == 0
        && plans_removed == 0
        && batches_removed == 0
        && downloads_removed == 0
    {
        notes.push("nothing to prune".to_string());
    }
    return Ok(UpdateGcReport {
        removed: RemovedCounts {
            versions: versions_removed,
            plans: plans_removed,
            batches: batches_removed,
            downloads: downloads_removed,
        },
        bytes_freed: version_bytes.saturating_add(record_bytes).saturating_add(download_bytes),
        dry_run,
        notes,
    });
}

/// Prune downloaded update archives older than the retention window. They are
/// re-fetchable from the plan's bound URL/hash, so this only costs a download on
/// a future reapply.
fn prune_downloads(
    game_root: &Path,
    dry_run: DryRun,
) -> Result<(usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let root = state_directory(game_root)
        .join("downloads")
        .join("updates");
    let Ok(entries) = fs::read_dir(&root)
    else
    {
        return Ok((0, 0));
    };
    let age = Duration::from_secs(DOWNLOAD_RETENTION_DAYS * SECONDS_PER_DAY);
    let mut bytes = 0u64;
    let mut old = Vec::new();
    for mod_entry in entries.flatten()
    {
        let mod_dir = mod_entry.path();
        if !mod_dir.is_dir()
        {
            continue;
        }
        let Ok(files) = fs::read_dir(&mod_dir)
        else
        {
            continue;
        };
        for file in files.flatten()
        {
            let path = file.path();
            if !path.is_file()
            {
                continue;
            }
            let Ok(metadata) = fs::metadata(&path)
            else
            {
                continue;
            };
            let elapsed = metadata
                .modified()
                .ok()
                .and_then(|modified| SystemTime::now().duration_since(modified).ok());
            if elapsed.map(|elapsed| elapsed >= age).unwrap_or(false)
            {
                bytes = bytes.saturating_add(metadata.len());
                old.push(path);
            }
        }
    }
    let removed = old.len();
    if !dry_run && !old.is_empty()
    {
        super::trash::move_paths_to_trash(game_root, "update-download", &old)?;
    }
    return Ok((removed, bytes));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the retained update state under judgment is what these name.
    const SAMPLE_COUNT: usize = 3;
    const SAMPLE_REMOVED: usize = 2;
    const SAMPLE_KEEP_VERSIONS: usize = 10;
    const SAMPLE_KEEP_PLANS: usize = 10;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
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
        fs::create_dir_all(&source).fixture("create source");
        fs::write(source.join("a.dat"), b"one").fixture("write source");
        for index in 0..SAMPLE_COUNT
        {
            super::super::update_history::capture_current_version(
                &root,
                "m",
                &format!("capture-{index}"),
            )
            .fixture("capture");
        }
        let plans = state_directory(&root).join("update").join("plans");
        let batches = state_directory(&root).join("update").join("batches");
        fs::create_dir_all(&plans).fixture("create plans");
        fs::create_dir_all(&batches).fixture("create batches");
        for index in 0..SAMPLE_COUNT
        {
            fs::write(plans.join(format!("p{index}.json")), b"{}").fixture("write plan");
            fs::write(batches.join(format!("b{index}.json")), b"{}").fixture("write batch");
        }
        let report = prune_update_state(&root, 1, 1, DryRun::Apply).fixture("prune");
        assert_eq!(report.removed.versions, SAMPLE_REMOVED);
        assert_eq!(report.removed.plans, SAMPLE_REMOVED);
        assert_eq!(report.removed.batches, SAMPLE_REMOVED);
        assert!(report.bytes_freed > 0);
        assert!(state_directory(&root).join("trash").is_dir());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn prunes_old_update_downloads()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-gc-downloads-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let downloads = state_directory(&root)
            .join("downloads")
            .join("updates")
            .join("m");
        fs::create_dir_all(&downloads).fixture("create downloads");
        let old = downloads.join("old.zip");
        let fresh = downloads.join("fresh.zip");
        fs::write(&old, b"old").fixture("write old");
        fs::write(&fresh, b"fresh").fixture("write fresh");
        fs::File::options()
            .write(true)
            .open(&old)
            .fixture("open old")
            .set_modified(
                SystemTime::now() - Duration::from_secs((DOWNLOAD_RETENTION_DAYS + 1) * SECONDS_PER_DAY),
            )
            .fixture("age old");
        let report = prune_update_state(&root, SAMPLE_KEEP_VERSIONS, SAMPLE_KEEP_PLANS, DryRun::Apply).fixture("prune");
        assert_eq!(report.removed.downloads, 1);
        assert!(!old.exists());
        assert!(fresh.exists(), "a recent download is kept");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
