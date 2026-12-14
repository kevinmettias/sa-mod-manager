/// Crash logs quote ten trailing lines; 1 MiB is the read cap.
const CRASH_TAIL_LINES: usize = 10;
const MAX_LOG_BYTES: u64 = 1_048_576;
/// Fixture values: the special-K report under judgment is what this names.
#[cfg(test)]
const SAMPLE_FILE_COUNT: usize = 2;
use crate::prelude::{AppError, Path, PathBuf, Serialize};
use std::fs;

/// Special K's on-disk state relevant to a modded game. Special K owns
/// injection and its own configuration; the manager only reads it and reports
/// whether a game is blacklisted, whitelisted, or has a local profile.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKStatus
{
    pub(crate) root: String,
    pub(crate) blacklist_entries: usize,
    pub(crate) whitelist_entries: usize,
    pub(crate) profile_games: Vec<String>,
    pub(crate) instances: Vec<SpecialKInstanceStatus>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKInstanceStatus
{
    pub(crate) instance_id: String,
    pub(crate) root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    /// The profile's `crash.log`, when Special K recorded one. A non-blacklisted
    /// game with a profile is injected; a crash log is the evidence it hurt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) crash_log: Option<String>,
    pub(crate) blacklist_matches: Vec<String>,
    pub(crate) whitelist_matches: Vec<String>,
}

/// Read Special K's blacklist, whitelist and profile folders, then match them
/// against the registered game roots. Purely read-only; no injection change.
pub(crate) fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, AppError>
{
    let global = special_k_root.join("Global");
    if !special_k_root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "Special K folder not found: {}",
            special_k_root.display()
        )));
    }
    let blacklist = read_entry_list(&global.join("blacklist.ini"));
    let whitelist = read_entry_list(&global.join("whitelist.ini"));
    let profiles = profile_folder_names(&special_k_root.join("Profiles"));
    let mut statuses = Vec::new();
    for instance in instances
    {
        let normalized_root = normalize_path_text(&instance.root.display().to_string());
        let blacklist_matches = matching_entries(&blacklist, &normalized_root);
        let whitelist_matches = matching_entries(&whitelist, &normalized_root);
        let profile = profile_for_instance(instance, &profiles);
        let crash_log = profile.as_ref().and_then(|profile| {
            let path = special_k_root
                .join("Profiles")
                .join(profile)
                .join("logs")
                .join("crash.log");
            if path.is_file()
            {
                return Some(path.display().to_string());
            }
            return None;
        });
        statuses.push(SpecialKInstanceStatus {
            instance_id: instance.instance_id.clone(),
            root: instance.root.display().to_string(),
            profile,
            crash_log,
            blacklist_matches,
            whitelist_matches,
        });
    }
    return Ok(SpecialKStatus {
        root: special_k_root.display().to_string(),
        blacklist_entries: blacklist.len(),
        whitelist_entries: whitelist.len(),
        profile_games: profiles,
        instances: statuses,
    });
}

/// Special K's own log files for one game profile. The manager reads them for
/// diagnosis; it never edits, rotates or deletes them.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKGameLogs
{
    pub(crate) instance_id: String,
    pub(crate) profile: String,
    pub(crate) log_folder: String,
    pub(crate) files: Vec<SpecialKLogFile>,
    /// The last non-empty lines of `crash.log`, when present.
    pub(crate) crash_tail: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKLogFile
{
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) modified_unix: u64,
}

fn read_entry_list(path: &Path) -> Vec<String>
{
    let Ok(text) = fs::read_to_string(path) else
    {
        return Vec::new();
    };
    return text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(';') && !line.starts_with('#'))
        .map(str::to_string)
        .collect();
}

fn matching_entries(entries: &[String], normalized_root: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| normalized_root.contains(&normalize_entry(entry)))
        .cloned()
        .collect();
}

/// Normalize an SK blacklist/whitelist entry: SK writes escaped backslashes in
/// some files, and matching is against a case-folded, slash-normalized path.
fn normalize_entry(entry: &str) -> String
{
    let unescaped = entry.replace("\\\\", "\\");
    return normalize_path_text(&unescaped);
}

/// The names a Special K profile could use for one install: Steam's manifest
/// name, when present, and the install's common folder name.
pub(crate) struct SteamInstanceNames
{
    pub(crate) instance_id: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest_name: Option<String>,
    pub(crate) common_folder: Option<String>,
}

/// Collect per-game Special K log inventories, plus a crash-log tail where one
/// exists. Games without an SK profile are omitted (they never ran under SK).
pub(crate) fn collect_special_k_logs(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<Vec<SpecialKGameLogs>, AppError>
{
    if !special_k_root.is_dir()
    {
        return Err(AppError::Usage(format!(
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
        if !logs_folder.is_dir()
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
        .filter(|entry| entry.path().is_file())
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
    return lines[start..].to_vec();
}

/// Build the profile-matching names for Special K from Steam status rows. One
/// owner for the mapping keeps doctor, the support bundle and the CLI report
/// agreeing on how a game is named.
pub(crate) fn steam_instance_names(
    statuses: &[super::steam::SteamGameStatus],
) -> Vec<SteamInstanceNames>
{
    return statuses
        .iter()
        .map(|status| SteamInstanceNames {
            instance_id: status.instance_id.clone(),
            root: PathBuf::from(&status.root),
            manifest_name: status.name.clone(),
            common_folder: status.common_folder.clone(),
        })
        .collect();
}

/// The default Special K installation folders to probe when no root is given.
pub(crate) fn default_special_k_roots() -> Vec<PathBuf>
{
    let mut roots = Vec::new();
    if let Some(program_files) = std::env::var_os("ProgramFiles")
    {
        roots.push(PathBuf::from(program_files).join("Special K"));
    }
    roots.push(PathBuf::from(r"C:\Program Files\Special K"));
    roots.dedup();
    return roots;
}

/// Format one instance row for the text report.
pub(crate) fn special_k_status_line(status: &SpecialKInstanceStatus) -> String
{
    let profile = status
        .profile
        .as_deref()
        .map(|profile| format!("profile: {profile}"))
        .unwrap_or_else(|| "no local profile".to_string());
    let blocked = if status.blacklist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" BLACKLISTED by {}", status.blacklist_matches.join(", "))
    };
    let allowed = if status.whitelist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" whitelisted by {}", status.whitelist_matches.join(", "))
    };
    let crashed = if status.crash_log.is_some()
    {
        " CRASH LOG"
    }
    else
    {
        ""
    };
    return format!("{}: {profile}{blocked}{allowed}{crashed}", status.instance_id);
}

/// Text rendering for `sk status`; the CLI handles only JSON.
pub(crate) fn render_special_k_status(status: &SpecialKStatus) -> String
{
    let mut rows = vec![format!(
        "Special K: {} ({} blacklist, {} whitelist entry(ies), {} profile(s))",
        status.root,
        status.blacklist_entries,
        status.whitelist_entries,
        status.profile_games.len()
    )];
    for instance in &status.instances
    {
        rows.push(format!("  {}", special_k_status_line(instance)));
    }
    return rows.join("
");
}

/// Text rendering for `sk logs`; the CLI handles only JSON.
pub(crate) fn render_special_k_logs(games: &[SpecialKGameLogs]) -> String
{
    if games.is_empty()
    {
        return "no Special K game logs for registered installs".to_string();
    }
    let mut rows = Vec::new();
    for game in games
    {
        rows.push(format!(
            "{}: profile \"{}\" logs at {}",
            game.instance_id, game.profile, game.log_folder
        ));
        for file in &game.files
        {
            rows.push(format!(
                "  {}: {} byte(s), modified unix {}",
                file.name, file.bytes, file.modified_unix
            ));
        }
        if !game.crash_tail.is_empty()
        {
            rows.push("  crash.log tail:".to_string());
            for line in &game.crash_tail
            {
                rows.push(format!("    {line}"));
            }
        }
    }
    return rows.join("
");
}

fn profile_folder_names(profiles: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(profiles) else
    {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    return names;
}
fn profile_for_instance(instance: &SteamInstanceNames, profiles: &[String]) -> Option<String>
{
    let mut candidates = Vec::new();
    if let Some(name) = &instance.manifest_name
    {
        candidates.push(name.clone());
    }
    if let Some(folder) = &instance.common_folder
    {
        candidates.push(folder.clone());
    }
    return profiles
        .iter()
        .find(|profile| {
            candidates
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(profile))
        })
        .cloned();
}

fn normalize_path_text(value: &str) -> String
{
    return value.replace('\\', "/").to_ascii_lowercase();
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn blacklist_entries_match_escaped_paths_and_profiles_are_found()
    {
        let special_k = fixture_root("status");
        fs::create_dir_all(special_k.join("Global")).fixture("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Probe Game"))
            .fixture("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Probe Game\n; comment\n\n",
        )
        .fixture("write blacklist");
        fs::write(special_k.join("Global").join("whitelist.ini"), "")
            .fixture("write whitelist");

        let game_root = special_k
            .join("Library")
            .join("steamapps")
            .join("common")
            .join("Probe Game")
            .join("nested");
        fs::create_dir_all(&game_root).fixture("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).fixture("status");
        assert_eq!(status.blacklist_entries, 1);
        assert_eq!(status.whitelist_entries, 0);
        let instance = &status.instances[0];
        assert_eq!(instance.profile.as_deref(), Some("Probe Game"));
        assert_eq!(instance.blacklist_matches, vec!["common\\\\Probe Game".to_string()]);
        assert!(special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    #[test]
    fn an_unrelated_game_has_no_matches_or_profile()
    {
        let special_k = fixture_root("unrelated");
        fs::create_dir_all(special_k.join("Global")).fixture("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Other Game"))
            .fixture("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Other Game\n",
        )
        .fixture("write blacklist");
        let game_root = special_k.join("Library").join("Probe Game");
        fs::create_dir_all(&game_root).fixture("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).fixture("status");
        let instance = &status.instances[0];
        assert!(instance.blacklist_matches.is_empty());
        assert!(instance.profile.is_none());
        assert!(!special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    #[test]
    fn game_logs_are_inventoried_with_a_crash_tail()
    {
        let special_k = fixture_root("logs");
        fs::create_dir_all(special_k.join("Profiles").join("Probe Game").join("logs"))
            .fixture("create fixture");
        fs::write(
            special_k.join("Profiles").join("Probe Game").join("logs").join("SpecialK.log"),
            "info\n",
        )
        .fixture("write log");
        fs::write(
            special_k.join("Profiles").join("Probe Game").join("logs").join("crash.log"),
            "first line\n\nException caught\nGame crashed\n",
        )
        .fixture("write crash log");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: special_k.join("Library").join("Probe Game"),
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let games = collect_special_k_logs(&special_k, &instances).fixture("logs");
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].files.len(), SAMPLE_FILE_COUNT);
        assert_eq!(
            games[0].crash_tail,
            vec!["first line".to_string(), "Exception caught".to_string(), "Game crashed".to_string()]
        );
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    fn fixture_root(name: &str) -> PathBuf
    {
        return env::temp_dir().join(format!(
            "sa-mod-manager-special-k-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
    }
}
