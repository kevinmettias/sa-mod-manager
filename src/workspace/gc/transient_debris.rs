//! Sweeps for leftovers of interrupted work: source-swap folders, killed commands' scratch and atomic-write staging files.

use std::time::Duration;
use super::{Path, GcReport, fs, is_older_than, path_size, PathBuf};

/// Collect transient source-swap leftovers from each mod's library directory.
pub(super) fn collect_orphan_sources(directory: &Path, staging_age: Duration, report: &mut GcReport)
{
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let mod_dir = entry.path();
        if !mod_dir.is_dir()
        {
            continue;
        }
        let Ok(inner) = fs::read_dir(&mod_dir) else {
            continue;
        };
        // A swap renames the current source aside before renaming the new one
        // into place; interrupted between the two, the replaced folder is the
        // mod's only copy, not debris.
        let swap_finished = mod_dir.join("source").exists();
        for candidate in inner.filter_map(|candidate| candidate.ok())
        {
            let path = candidate.path();
            let name = candidate.file_name().to_string_lossy().to_string();
            // Staging for an import (`.pending-source-`) and for a version
            // restore (`.pending-version-`) is never the mod's live copy.
            let transient = name.starts_with(".pending-source-")
                || name.starts_with(".pending-version-")
                || (name.starts_with(".replaced-source-") && swap_finished);
            if transient && is_older_than(&path, staging_age)
            {
                report.freed_bytes = report.freed_bytes.saturating_add(path_size(&path));
                report.orphan_sources.push(path);
            }
        }
    }
}

/// Entries of the manager's tmp/ older than the transient window. Every one is
/// scratch its command removes when it finishes; one still there afterwards
/// was left by a process that was killed. Their names carry the owning
/// process id (`unpacked-<pid>-<n>`, `vfs-launch-<pid>-<time>`), and one whose
/// process still runs is in use (a long VFS session mounts its staging).
pub(super) fn collect_stale_scratch(directory: &Path, age: Duration, report: &mut GcReport)
{
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let owner = name
            .split(['-', '.'])
            .find_map(|token| token.parse::<u32>().ok());
        if owner.is_some_and(super::super::transaction::is_process_alive) || !is_older_than(&path, age)
        {
            continue;
        }
        report.freed_bytes = report.freed_bytes.saturating_add(path_size(&path));
        report.staging.push(path);
    }
}

pub(super) fn collect_stale_staging_files(
    directory: &Path,
    skip: &[PathBuf],
    age: Duration,
    report: &mut GcReport,
)
{
    let Ok(entries) = fs::read_dir(directory)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let Ok(file_type) = entry.file_type()
        else
        {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir()
        {
            if !skip.contains(&path)
            {
                collect_stale_staging_files(&path, skip, age, report);
            }
            continue;
        }
        if !file_type.is_file()
        {
            continue;
        }
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if entry.file_name().to_string_lossy().contains(".staging-")
            && is_older_than(&path, age)
        {
            report.freed_bytes = report.freed_bytes.saturating_add(path_size(&path));
            report.staging.push(path);
        }
    }
}
