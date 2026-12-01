mod adopt;
mod bootstrap;
mod cleo_deps;
mod compat;
mod cleo_diagnostics;
mod content_identity;
mod dependencies;
mod doctor;
mod executables;
mod game;
mod game_version;
mod gc;
mod import;
mod infrastructure;
mod instances;
mod membership;
mod mod_config;
mod mod_meta;
mod mod_remove;
mod modloader_priority;
mod oiv;
mod overwrite;
mod preflight;
mod profiles;
mod saves;
mod scan;
mod separators;
mod state;
mod state_report;

pub(crate) use adopt::{
    AdoptCandidate, AdoptReport, DirectChange, collect_adopt_report,
};
pub(crate) use bootstrap::{
    BootstrapCheck, BootstrapReport, collect_bootstrap_report, learn_bootstrap_baseline,
};
pub(crate) use compat::{
    CompatFinding, ExplainedTarget, Explanation, ProviderInfo, check_profile_compat,
    explain_target,
};
pub(crate) use content_identity::{PackageTreeManifest, TreeFile, hash_tree, sha256_file};
pub(crate) use dependencies::{
    Dependency, DependencyStatus, builtin_dependencies, collect_dependency_status,
    dependency_catalog, fetch_dependency, print_dependencies, write_catalog_template,
};
pub(crate) use doctor::{
    DoctorReport, DoctorSummary, Finding, Severity, collect_doctor_report, print_last_run,
};
pub(crate) use executables::{Executable, read_executables, write_executables};
pub(crate) use game::{
    CleoDiagnostics, CleoRuntime, collect_cleo_diagnostics, detect_cleo_runtime, inspect_game,
};
pub(crate) use game_version::{GameVersion, detect_game_version};
pub(crate) use gc::{DEFAULT_GC_KEEP, GcReport, collect_gc, run_gc};
pub(crate) use infrastructure::{InfrastructureItem, inspect_infrastructure};
pub(crate) use import::{import_package, import_package_with_options, read_import_manifest, target_template};
pub(crate) use instances::{
    GameInstance, instance_registry_path, load_instances, register_installs, render_instances,
    resolve_instance_root,
};
pub(crate) use membership::ProfileModSelection;
pub(crate) use membership::{
    remove_mod_from_profile_json, set_all_profile_mods, set_profile_mod_activation,
    set_profile_mod_order, set_profile_mod_order_list,
};
pub(crate) use mod_config::{
    append_mod_config_install_root, set_mod_config_review, update_mod_config_install_root,
    write_mod_config_json, write_mod_config_json_with_source,
};
pub(crate) use mod_meta::{ModMeta, read_mod_meta, write_mod_meta};
pub(crate) use mod_remove::{ModRemoval, plan_mod_removal, remove_mod};
pub(crate) use modloader_priority::{
    apply_modloader_priorities, read_modloader_overrides, write_modloader_overrides,
};
pub(crate) use oiv::{OivExportRequest, export_oiv};
pub(crate) use overwrite::collect_overwrite_files;
pub(crate) use preflight::{PreflightOutcome, preflight_profile};
pub(crate) use profiles::{
    ProfileCopyRequest, ProfileRenameRequest, ProfileRootEnabledState, ProfileRootSelector,
    add_mod_to_profile_json, copy_profile, create_profile, delete_profile, list_profiles,
    load_profile_for_edit, profile_launch_settings, profile_variant, read_active_profile, rename_profile,
    set_active_profile, set_profile_launch_args, set_profile_root_override,
    set_profile_root_target, show_profile_json, write_profile_json, write_profile_json_file,
};
pub(crate) use saves::{
    SaveFile, SavePolicyOverrides, SaveProfileRecord, SaveReconstruction, SaveSnapshot,
    ReconstructionCandidate, discover_save_root, discover_save_root_for_adapter,
    observe_saves_for_journal, profile_for_save, prune_save_snapshots, reconstruct_save,
    resolve_save_policy, save_history, scan_saves, scan_saves_for_adapter, snapshot_saves,
};
pub(crate) use scan::scan_roots;
pub(crate) use separators::{Separator, read_separators, write_separators};
pub(crate) use state::{ensure_state, init_state};
pub(crate) use state_report::{
    StateMod, StateReport, collect_state_report, render_state_report_markdown,
};
