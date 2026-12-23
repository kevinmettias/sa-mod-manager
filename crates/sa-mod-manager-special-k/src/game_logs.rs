//! The `sk logs` inventory: per-game Special K log files and the crash-log tail.

use crate::profile_lookup::{profile_folder_names, profile_for_instance};
use crate::{SpecialKError, SteamInstanceNames};
use serde::{Deserialize, Serialize};
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

/// Crash logs quote ten trailing lines; 1 MiB is the read cap.
const CRASH_TAIL_LINES: usize = 10;

const MAX_LOG_BYTES: u64 = 1_048_576;

/// Special K's own log files for one game profile. The manager reads them for
/// diagnosis; it never edits, rotates or deletes them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpecialKGameLogs
{
    pub instance_id: String,
    pub profile: String,
    pub log_folder: String,
    pub files: Vec<SpecialKLogFile>,
    /// The last non-empty lines of `crash.log`, when present.
    pub crash_tail: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpecialKLogFile
{
    pub name: String,
    pub bytes: u64,
    pub modified_unix: u64,
}

/// Collect per-game Special K log inventories, plus a crash-log tail where one
/// exists. Games without an SK profile are omitted (they never ran under SK).
pub fn collect_special_k_logs(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<Vec<SpecialKGameLogs>, SpecialKError>
{
    if !fs::is_dir(special_k_root)
    {
        return Err(SpecialKError::usage(format!(
            "Special K folder not found: {}",
            special_k_root.display()
        )));
    }
    let profiles = profile_folder_names(&special_k_root.join("Profiles"));
    let mut games = Vec::new();
    for instance in instances
    {
        let Some(profile) = profile_for_instance(instance, &profiles) else
        {
            continue;
        };
        let logs_folder = special_k_root.join("Profiles").join(&profile).join("logs");
        if !fs::is_dir(&logs_folder)
        {
            continue;
        }
        games.push(SpecialKGameLogs {
            instance_id: instance.instance_id.clone(),
            profile,
            log_folder: logs_folder.display().to_string(),
            files: log_files(&logs_folder),
            crash_tail: tail_lines(&logs_folder.join("crash.log"), CRASH_TAIL_LINES),
        });
    }
    return Ok(games);
}

fn log_files(logs_folder: &Path) -> Vec<SpecialKLogFile>
{
    let Ok(entries) = fs::read_dir(logs_folder) else
    {
        return Vec::new();
    };
    let mut files: Vec<SpecialKLogFile> = entries
        .flatten()
        .filter(|entry| fs::is_file(&entry.path()))
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            return Some(SpecialKLogFile {
                name: entry.file_name().to_str()?.to_string(),
                bytes: metadata.len(),
                modified_unix: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0),
            });
        })
        .collect();
    files.sort_by(|left, right| left.name.cmp(&right.name));
    return files;
}

/// The last `limit` non-empty lines of a small text file. Large logs are not
/// read: the inventory still names them, which is enough to point a reader at
/// the file.
fn tail_lines(path: &Path, limit: usize) -> Vec<String>
{
    let Ok(metadata) = fs::metadata(path) else
    {
        return Vec::new();
    };
    if metadata.len() > MAX_LOG_BYTES
    {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(path) else
    {
        return Vec::new();
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let lines: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let start = lines.len().saturating_sub(limit);
    return lines.into_iter().skip(start).collect();
}
