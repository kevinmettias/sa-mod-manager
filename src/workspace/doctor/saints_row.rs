//! The Saints Row doctor report: game-specific findings come from the extracted
//! game-doctor crate; shared collectors and package-resolved inputs are wired
//! here.

use super::*;

pub(super) fn collect_saints_row_doctor(
    game_root: &Path,
    install: &GameInstall,
    doctor_profile: &str,
) -> DoctorReport
{
    let variant_executables: Vec<String> = install
        .variants
        .iter()
        .flat_map(|variant| variant.executables.iter().cloned())
        .collect();
    let adopt_spec = crate::game::GameContext::resolve(game_root).compiled_adopt_spec();
    let empty_names: Vec<String> = Vec::new();
    let (runtime_patch_names, runtime_patch_prefixes) = match &adopt_spec
    {
        Some(spec) =>
        {
            (spec.runtime_patch_names.as_slice(), spec.runtime_patch_prefixes.as_slice())
        }
        None => (empty_names.as_slice(), empty_names.as_slice()),
    };
    let read_text = |path: &Path| read_text_any_encoding(path);
    let read_capped = |path: &Path, limit: u64| {
        return crate::prelude::read_capped(path, limit).map_err(|error| error.to_string());
    };
    let pe_large_address_aware =
        |path: &Path| super::super::bootstrap::pe_large_address_aware(path);
    let context = sa_mod_manager_game_doctors::SaintsRowContext {
        game_root,
        install_root: Path::new(&install.root),
        variant_executables: &variant_executables,
        runtime_patch_names,
        runtime_patch_prefixes,
        max_log_tail_bytes: MAX_LOG_TAIL_BYTES,
        max_control_file_bytes: MAX_CONTROL_FILE_BYTES,
        read_text: &read_text,
        read_capped: &read_capped,
        pe_large_address_aware: &pe_large_address_aware,
    };
    let mut findings = super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::collect_saints_row_findings(&context, doctor_profile),
    );
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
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
