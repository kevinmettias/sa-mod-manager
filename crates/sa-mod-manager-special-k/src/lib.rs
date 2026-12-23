//! Read-only Special K status, profile logs and the local GTA San Andreas
//! wrapper configuration.

mod entry_lists;
mod game_logs;
mod local;
mod local_config;
mod profile_lookup;
mod session_injection;
mod status;
mod text_report;

use std::path::{Path, PathBuf};

pub use self::game_logs::{SpecialKGameLogs, SpecialKLogFile, collect_special_k_logs};
pub use self::local::{
    LocalEnvironmentHost, OverlayEntryInfo, SpecialKLocalStatus, ensure_for_launch,
    install_special_k_local, remove_special_k_local, special_k_local_status,
};
pub use self::local_config::{
    ConfigPolicy, LOCAL_CONFIG, LOCAL_OWNER, LOCAL_PROXY, SPECIAL_K_32, SPECIAL_K_SA_INI,
    UTF16_LE_BOM, utf16le_with_bom,
};
pub use self::session_injection::injected_log;
pub use self::status::{
    SpecialKInstanceStatus, SpecialKStatus, collect_special_k_status,
};
pub use self::text_report::{
    render_special_k_logs, render_special_k_status, special_k_status_line,
};

/// An error with a user-facing reason, mapped to the host's usage error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecialKError
{
    message: String,
}

impl SpecialKError
{
    pub fn usage(message: impl Into<String>) -> Self
    {
        return Self {
            message: message.into(),
        };
    }
}

impl std::fmt::Display for SpecialKError
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return formatter.write_str(&self.message);
    }
}

impl std::error::Error for SpecialKError {}

/// The names a Special K profile could use for one install: Steam's manifest
/// name, when present, and the install's common folder name.
pub struct SteamInstanceNames
{
    pub instance_id: String,
    pub root: PathBuf,
    pub manifest_name: Option<String>,
    pub common_folder: Option<String>,
}

/// The default Special K installation folders to probe when no root is given.
pub fn default_special_k_roots() -> Vec<PathBuf>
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
