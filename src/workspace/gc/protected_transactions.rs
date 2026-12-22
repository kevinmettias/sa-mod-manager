//! Transactions gc must keep: pending runs, the install lock, runs never rolled back and permanent installs still applied.

use crate::model::DeployEventKind;
use super::{Path, BTreeSet, AppError, fs, OsStr, unescape_value, state_directory, BTreeMap};

pub(super) fn protected_txids(state: &Path) -> Result<BTreeSet<String>, AppError>
{
    let mut protected = BTreeSet::new();
    let pending_root = state.join("pending-runs");
    if let Ok(entries) = fs::read_dir(&pending_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if let Some(stem) = path.file_stem().and_then(OsStr::to_str)
            {
                protected.insert(stem.to_string());
            }
            if let Ok(text) = fs::read_to_string(&path)
            {
                protect_journal_entries(&text, &mut protected);
            }
        }
    }
    if let Ok(text) = fs::read_to_string(state.join("install.lock"))
    {
        for line in text.lines()
        {
            if let Some(value) = line.strip_prefix("txid=")
            {
                protected.insert(unescape_value(value));
            }
        }
    }
    return Ok(protected);
}

/// Permanent installs still in the game folder. `install --permanent` leaves
/// its files in place, and its journal and backups are how `rollback` takes
/// them back out, so they are kept until the deploy history records that
/// rollback (as it does for runs). The header says what a journal records,
/// since a package can be named like a run: an install's names its
/// `package_id` and has no `mode`.
pub(crate) fn permanent_installs_still_applied(game_root: &Path, state: &Path) -> BTreeSet<String>
{
    let rolled_back: BTreeSet<String> = crate::planning::read_deploy_history(game_root)
        .into_iter()
        .filter(|event| event.kind == DeployEventKind::RolledBack)
        .map(|event| {
            let name = event.journal.rsplit('/').next().unwrap_or(&event.journal);
            return name.strip_suffix(".journal").unwrap_or(name).to_string();
        })
        .collect();
    let Ok(entries) = fs::read_dir(state.join("journals")) else {
        return BTreeSet::new();
    };
    let mut applied = BTreeSet::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(txid) = name.strip_suffix(".journal") else {
            continue;
        };
        if rolled_back.contains(&txid.to_ascii_lowercase()) || !has_permanent_install_record(&entry.path())
        {
            continue;
        }
        applied.insert(txid.to_string());
    }
    return applied;
}

/// The header lines a journal writes before its first record.
pub(super) const HEADER_LINES: usize = 16;

/// Whether a journal's header is a permanent install's. Only the header is
/// read: an install journal holds a line per copied file.
pub(super) fn has_permanent_install_record(journal: &Path) -> bool
{
    use std::io::BufRead;
    let Ok(file) = fs::File::open(journal) else {
        return false;
    };
    let mut package = false;
    for line in std::io::BufReader::new(file)
        .lines()
        .take(HEADER_LINES)
        .map_while(Result::ok)
    {
        if line.starts_with("mode=")
        {
            return false;
        }
        package |= line.starts_with("package_id=");
    }
    return package;
}

/// Transactions that must not be garbage-collected: an active ephemeral run
/// (`.pending-runs/*.pending`) or a permanent install lock.
/// Runs the deploy history shows were prepared and never rolled back. They
/// are still in the game folder, and their journal and backups are the only
/// way to take them out again, whether or not a pending-run record names them:
/// a run prepared from the command line, or one whose cleanup failed, has
/// none. Paired by transaction id, the journal's file name, which does not
/// depend on how the journal path was typed.
/// Runs whose files are still in the game folder and can still be cleaned up:
/// prepared, never rolled back, with their journal in place.
pub(crate) fn applied_runs(game_root: &Path) -> Vec<String>
{
    let journals = state_directory(game_root).join("journals");
    return runs_still_applied(game_root)
        .into_iter()
        .filter(|txid| journals.join(format!("{txid}.journal")).is_file())
        .collect();
}

pub(crate) fn runs_still_applied(game_root: &Path) -> BTreeSet<String>
{
    let mut last_event: BTreeMap<String, DeployEventKind> = BTreeMap::new();
    for event in crate::planning::read_deploy_history(game_root)
    {
        let name = event.journal.rsplit('/').next().unwrap_or(&event.journal);
        let txid = name.strip_suffix(".journal").unwrap_or(name).to_string();
        last_event.insert(txid, event.kind);
    }
    return last_event
        .into_iter()
        .filter(|(_, kind)| *kind == DeployEventKind::Prepared)
        .map(|(txid, _)| txid)
        .collect();
}

/// Find `*.staging-*` debris files under the manager state, outside the
/// `skip` folders. Directory entries are walked without following links, so a
/// junction cannot pull the sweep out of the state tree.
/// Record the revisions named by a journal file's `journal=` lines.
pub(super) fn protect_journal_entries(text: &str, protected: &mut BTreeSet<String>)
{
    for line in text.lines()
    {
        let Some(value) = line.strip_prefix("journal=") else {
            continue;
        };
        let Some(stem) = Path::new(value).file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        protected.insert(stem.to_string());
    }
}
