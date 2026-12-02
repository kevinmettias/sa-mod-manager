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
        statuses.push(SpecialKInstanceStatus {
            instance_id: instance.instance_id.clone(),
            root: instance.root.display().to_string(),
            profile,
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

/// The names a Special K profile could use for one install: Steam's manifest
/// name, when present, and the install's common folder name.
pub(crate) struct SteamInstanceNames
{
    pub(crate) instance_id: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest_name: Option<String>,
    pub(crate) common_folder: Option<String>,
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

fn normalize_path_text(value: &str) -> String
{
    return value.replace('\\', "/").to_ascii_lowercase();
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
    return format!("{}: {profile}{blocked}{allowed}", status.instance_id);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::env;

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

    #[test]
    fn blacklist_entries_match_escaped_paths_and_profiles_are_found()
    {
        let special_k = fixture_root("status");
        fs::create_dir_all(special_k.join("Global")).expect("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Probe Game"))
            .expect("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Probe Game\n; comment\n\n",
        )
        .expect("write blacklist");
        fs::write(special_k.join("Global").join("whitelist.ini"), "")
            .expect("write whitelist");

        let game_root = special_k
            .join("Library")
            .join("steamapps")
            .join("common")
            .join("Probe Game")
            .join("nested");
        fs::create_dir_all(&game_root).expect("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).expect("status");
        assert_eq!(status.blacklist_entries, 1);
        assert_eq!(status.whitelist_entries, 0);
        let instance = &status.instances[0];
        assert_eq!(instance.profile.as_deref(), Some("Probe Game"));
        assert_eq!(instance.blacklist_matches, vec!["common\\\\Probe Game".to_string()]);
        assert!(special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).expect("remove fixture");
    }

    #[test]
    fn an_unrelated_game_has_no_matches_or_profile()
    {
        let special_k = fixture_root("unrelated");
        fs::create_dir_all(special_k.join("Global")).expect("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Other Game"))
            .expect("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Other Game\n",
        )
        .expect("write blacklist");
        let game_root = special_k.join("Library").join("Probe Game");
        fs::create_dir_all(&game_root).expect("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).expect("status");
        let instance = &status.instances[0];
        assert!(instance.blacklist_matches.is_empty());
        assert!(instance.profile.is_none());
        assert!(!special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).expect("remove fixture");
    }
}
