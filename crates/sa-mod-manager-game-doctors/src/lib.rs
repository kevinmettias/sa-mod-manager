//! Game-specific doctor findings for GTA IV and GTA V installs.
//!
//! The host supplies package-resolved runtime log names and a provider hint
//! callback; this crate owns the compiled game-install inspection and returns
//! plain findings the manager appends to its report.

mod compiled;
mod dump_timestamp;
mod environment_integration;
mod files;
mod finding;
mod game_version;
mod gta_iv;
mod gta_sa;
mod gta_v;
mod juiced_log;
mod modloader_ini;
mod modloader_log;
mod saints_row;
mod script_log;
mod unmanaged_modloader;

use std::path::Path;

pub use self::environment_integration::{
    STEAM_STATE_UPDATE_REQUIRED, SpecialKInstanceInput, SpecialKLocalInput,
    SteamIntegrationInput, special_k_integration_findings, special_k_local_finding,
    steam_integration_findings,
};
pub use self::compiled::{CompiledDoctorInput, collect_compiled_doctor_findings};
pub use self::finding::{Finding, FindingDraft, Severity};
pub use self::game_version::{
    GameVersionDoctorInput, IncompatibleModInput, collect_game_version_findings,
};
pub use self::gta_iv::collect_gta_iv_findings;
pub use self::gta_sa::{
    BaselineDrift, DependencyInput, GtaSaContext, InfrastructureCheck,
    collect_gta_sa_findings,
};
pub use self::gta_v::collect_gta_v_findings;
pub use self::modloader_ini::{
    ModloaderIniContext, StalePruneInput, collect_modloader_ini_findings,
    collect_modloader_stale_findings,
};
pub use self::modloader_log::{
    LOG_FINDING_LIMIT, LogClassification, LogLineRole, classify_log_line,
    collect_modloader_log_findings, collect_modloader_log_fields,
};
pub use self::saints_row::{SaintsRowContext, collect_saints_row_findings};
pub use self::unmanaged_modloader::{
    ModTargetInput, UnmanagedModloaderContext, collect_unmanaged_modloader_findings,
};
/// Provider-file name groups the compiled doctor contexts ask hints for.
pub fn provider_hint_sets() -> &'static [&'static [&'static str]]
{
    return &[
        &["dinput8.dll", "dsound.dll"],
        &["ScriptHookDotNet.asi"],
        &["ScriptHook.dll"],
        &["dinput8.dll", "version.dll"],
        &["ScriptHookV.dll"],
    ];
}

pub use sa_mod_manager_cleo_runtime::{
    CleoDiagnostics, CleoRuntime, CleoScriptIssue, TextKeyConflict,
};

/// Inputs a package-driven host resolves before running a compiled game doctor.
pub struct DoctorContext<'a>
{
    pub game_root: &'a Path,
    /// Runtime log names from the loaded package's diagnostics data.
    pub runtime_logs: &'a [String],
    /// Hint naming imported mods that provide a missing runtime file, when any
    /// imported mod contains one of the requested file names.
    pub provider_hint: &'a dyn Fn(&[&str]) -> Option<String>,
}

impl DoctorContext<'_>
{
    pub(crate) fn detail_with_provider_hint(&self, base: &str, names: &[&str]) -> String
    {
        return match (self.provider_hint)(names)
        {
            Some(hint) =>
            {
                let mut detail = base.to_string();
                detail.push(' ');
                detail.push_str(&hint);
                detail
            }
            None => base.to_string(),
        };
    }
}
