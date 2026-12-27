//! Health tab actions: the doctor and install recovery, trash, state backups, experiment records, run preflight, adopting installed state, report export and file inspection.

use super::{BootstrapInstallReport, install_bootstrap, uninstall_bootstrap, PathBuf, AppError, collect_state_report, OsStr, render_state_report_markdown, fs, write_text_atomic, RunPlan, human_bytes, BaselineDiff, PreflightOutcome, collect_run_plan, acquire_run_lock, create_baseline, diff_baseline, preflight_profile, ForceMode, GcReport, run_gc, DEFAULT_GC_KEEP, DryRun, list_trash, restore_trash, empty_trash, inspect_archive, inspect_save_file, collect_bootstrap_report, interrupted_install, recover_interrupted_install, read_active_profile, apply_safe_doctor_fixes, AdoptApply, collect_adopt_report, unix_now, apply_adopt, Activation, ProfileMerge, StateBackupEntry, StateBackupRestoreReport, list_state_backups, StateBackupTarget, create_state_backup, verify_state_backup, restore_state_backup, prune_state_backups, verify_experiment, collect_completion_gate, export_experiment};

mod report_export;
mod run_preflight;
mod trash;
mod file_inspection;
mod doctor;
mod loader_files;
mod adoption;
mod state_backups;
mod experiment_records;
