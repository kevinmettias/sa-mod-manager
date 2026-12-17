use crate::prelude::PathBuf;

mod status;
mod entry_lists;
mod game_logs;
mod profile_lookup;
mod session_injection;
mod text_report;

pub(crate) use self::status::{SpecialKInstanceStatus, SpecialKStatus, collect_special_k_status};
use self::entry_lists::{matching_entries, normalize_path_text, read_entry_list};
pub(crate) use self::game_logs::{SpecialKGameLogs, collect_special_k_logs};
use self::profile_lookup::{profile_folder_names, profile_for_instance};
pub(crate) use self::text_report::{render_special_k_logs, render_special_k_status};
pub(crate) use self::session_injection::special_k_session_note;

/// The names a Special K profile could use for one install: Steam's manifest
/// name, when present, and the install's common folder name.
pub(crate) struct SteamInstanceNames
{
    pub(crate) instance_id: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest_name: Option<String>,
    pub(crate) common_folder: Option<String>,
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

#[cfg(test)]
mod tests;
