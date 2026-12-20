//! The GTA IV doctor report: game-specific findings come from the extracted
//! game-doctor crate; shared collectors and package-resolved inputs are wired
//! here.

use super::*;

pub(super) fn collect_gta_iv_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
{
    let episodes: Vec<String> = install
        .variants
        .iter()
        .flat_map(|variant| variant.episodes.iter())
        .cloned()
        .collect();
    let runtime_logs = super::script_hook_log::runtime_log_names(game_root);
    let provider_hint =
        |names: &[&str]| super::imported_provider_hint(game_root, names);
    let context = sa_mod_manager_game_doctors::DoctorContext {
        game_root,
        runtime_logs: &runtime_logs,
        provider_hint: &provider_hint,
    };
    let mut findings = super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::collect_gta_iv_findings(&context, &episodes),
    );
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
        game_root,
        profile: read_active_profile(game_root),
        activated_profile: None,
        findings,
        latest_journal,
        last_run,
    });
}
