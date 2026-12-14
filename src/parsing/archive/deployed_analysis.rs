//! Analysis of what deploying a package copies, unpacked into scratch when the package carries archives.

use std::sync::atomic::{AtomicU64, Ordering};
use super::{log_warn, PathBuf, fs, PackageReport, Path, AppError, is_nested_archive_entry, PackageKind, state_directory, ErrorContext, extract_archive_to_directory};

/// A scratch folder removed when it goes out of scope, whether or not the work
/// in it succeeded.
pub(super) struct ScratchFolder(PathBuf);

impl Drop for ScratchFolder
{
    fn drop(&mut self)
    {
        if self.0.exists()
            && let Err(err) = fs::remove_dir_all(&self.0)
        {
            log_warn!("could not remove scratch {}: {err}", self.0.display());
        }
    }
}

/// The analysis of what deploying `report.package` copies. Extracting a
/// package archive also unpacks the archives it carries (`Mod v1.zip` holding
/// `Mod.7z`, see [`extract_nested_archives`]), so the package's own listing
/// describes one opaque archive and a plan built from it copies nothing. Such
/// a package is extracted the way a deployment extracts it, into scratch under
/// the game's state folder, and `analyze` describes that tree; the report keeps
/// the package's path and kind, so the plan's id and records name the package.
/// A folder is deployed as it is and a `.wrap` is laid out by its manifest, so
/// either keeps its own analysis, as does an archive that carries none.
pub(crate) fn deployed_package_report(
    report: PackageReport,
    analyze: impl FnOnce(&Path) -> Result<PackageReport, AppError>,
) -> Result<PackageReport, AppError>
{
    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_SCRATCH: AtomicU64 = AtomicU64::new(0);
    let carries_archive = report
        .entries
        .iter()
        .any(|entry| !entry.is_dir && is_nested_archive_entry(&entry.path));
    // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
    if !carries_archive || report.package.is_dir() || matches!(report.kind, PackageKind::Wrap)
    {
        return Ok(report);
    }
    let scratch = ScratchFolder(state_directory(&report.game_root).join("tmp").join(format!(
        "unpacked-{}-{}",
        std::process::id(),
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    if scratch.0.exists()
    {
        fs::remove_dir_all(&scratch.0)
            .with_context(|| format!("clear analysis scratch {}", scratch.0.display()))?;
    }
    fs::create_dir_all(&scratch.0)
        .with_context(|| format!("create analysis scratch {}", scratch.0.display()))?;
    extract_archive_to_directory(&report.package, &scratch.0)?;
    let mut deployed = analyze(&scratch.0)?;
    deployed.package = report.package;
    deployed.kind = report.kind;
    return Ok(deployed);
}
