/// Browsing an IMG samples twenty entries; pruning edits fifty records.
const SAMPLE_BROWSE_LIMIT: usize = 20;
const PRUNE_RECORD_LIMIT: usize = 50;
type UiSaveRoots = (Vec<(String, PathBuf)>, Option<String>);

/// Which managed launch a request describes.
struct ManagedLaunchTarget
{
    backend: ManagedBackend,
    native: Option<NativeLaunchSettings>,
}

/// Whether a first-use vault copies the live saves or starts empty.
pub(crate) enum VaultStart
{
    InheritLive,
    Empty,
}

impl VaultStart
{
    fn is_inheriting_live(self) -> bool
    {
        return matches!(self, VaultStart::InheritLive);
    }
}

/// The status note a version rollback earns when the active profile's built
/// environment has to be rebuilt to match.
fn rollback_environment_note(game_root: &std::path::Path, mod_id: &str) -> Option<String>
{
    let active = read_active_profile(game_root);
    if active.is_empty()
    {
        return None;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let member = read_profile_json(&profile_path)
        .map(|profile| profile.mods.iter().any(|entry| entry.id == mod_id))
        .unwrap_or(false);
    if !member
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !environment_status(game_root, &active)
            .map(|status| status.built)
            .unwrap_or(false)
    {
        return None;
    }
    return Some(match rebuild_environment(game_root, &active)
    {
        Ok(report) => format!(
            "; environment rebuilt ({} overlay files)",
            report.stats.overlay_files
        ),
        Err(err) => format!("; environment not rebuilt: {err}"),
    });
}

/// Record the outcome of a managed native run. A blocking managed launch does
/// not populate `game_child`, so the worker writes the outcome before cleanup.
fn record_native_run_outcome(
    game_root: &Path,
    active: &ActiveRun,
    status: &std::process::ExitStatus,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = if status.success()
    {
        (RUN_RESULT_SUCCESS, status.code())
    }
    else
    {
        (RUN_RESULT_GAME_ERROR, status.code())
    };
    let outcome = RunOutcome {
        version: 1,
        txid: active.txid.clone(),
        profile: active.profile.clone(),
        result: result.to_string(),
        exit_code,
        duration_ms: Some(
            finished_unix
                .saturating_sub(active.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: active.launch_args.clone(),
        started_unix: active.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(game_root), &outcome)
    {
        log_warn!("could not record native run outcome: {err}");
    }
}


/// A managed launch to run: its profile, save set, adapter and roots.
struct ManagedLaunchPlan
{
    profile: String,
    save_set: String,
    adapter: Option<String>,
    roots: Vec<(String, PathBuf)>,
    target: ManagedLaunchTarget,
}
include!("part_05_impl01_01.rs");
include!("part_05_impl01_02.rs");
include!("part_05_impl01_03.rs");
include!("part_05_impl01_04.rs");
include!("part_05_impl01_05.rs");
include!("part_05_impl01_06.rs");
include!("part_05_impl01_07.rs");
include!("part_05_impl01_08.rs");
include!("part_05_impl01_09.rs");
include!("part_05_impl01_10.rs");
include!("part_05_impl01_11.rs");
include!("part_05_impl01_12.rs");
include!("part_05_impl01_13.rs");
include!("part_05_impl01_14.rs");
include!("part_05_impl01_15.rs");
include!("part_05_impl01_16.rs");
include!("part_05_impl01_17.rs");
include!("part_05_impl01_18.rs");
include!("part_05_impl01_19.rs");
include!("part_05_impl01_20.rs");
include!("part_05_impl01_21.rs");
include!("part_05_impl01_22.rs");
include!("part_05_impl01_23.rs");
include!("part_05_impl01_24.rs");
include!("part_05_impl01_25.rs");
include!("part_05_impl01_26.rs");
include!("part_05_impl01_27.rs");
include!("part_05_impl01_28.rs");
include!("part_05_impl01_29.rs");
include!("part_05_impl01_30.rs");
include!("part_05_impl01_31.rs");
include!("part_05_impl01_32.rs");
include!("part_05_impl01_33.rs");
include!("part_05_impl01_34.rs");
include!("part_05_impl01_35.rs");
include!("part_05_impl01_36.rs");
include!("part_05_impl01_37.rs");
include!("part_05_impl01_38.rs");
include!("part_05_impl01_39.rs");
include!("part_05_impl01_40.rs");
include!("part_05_impl01_41.rs");
include!("part_05_impl01_42.rs");
include!("part_05_impl01_43.rs");
include!("part_05_impl01_44.rs");
include!("part_05_impl01_45.rs");
include!("part_05_impl01_46.rs");
include!("part_05_impl01_47.rs");
include!("part_05_impl01_48.rs");
include!("part_05_impl01_49.rs");
include!("part_05_impl01_50.rs");
include!("part_05_impl01_51.rs");
include!("part_05_impl01_52.rs");
include!("part_05_impl01_53.rs");
include!("part_05_impl01_54.rs");
include!("part_05_impl01_55.rs");
include!("part_05_impl01_56.rs");
include!("part_05_impl01_57.rs");
include!("part_05_impl01_58.rs");
include!("part_05_impl01_59.rs");
include!("part_05_impl01_60.rs");
include!("part_05_impl01_61.rs");
include!("part_05_impl01_62.rs");
include!("part_05_impl01_63.rs");
include!("part_05_impl01_64.rs");
include!("part_05_impl01_65.rs");
include!("part_05_impl01_66.rs");
include!("part_05_impl01_67.rs");
include!("part_05_impl01_68.rs");
include!("part_05_impl01_69.rs");
include!("part_05_impl01_70.rs");
include!("part_05_impl01_71.rs");
include!("part_05_impl01_72.rs");
include!("part_05_impl01_73.rs");
include!("part_05_impl01_74.rs");
include!("part_05_impl01_75.rs");
include!("part_05_impl01_76.rs");
include!("part_05_impl01_77.rs");
include!("part_05_impl01_78.rs");
include!("part_05_impl01_79.rs");
include!("part_05_impl01_80.rs");
include!("part_05_impl01_81.rs");
include!("part_05_impl01_82.rs");
include!("part_05_impl01_83.rs");
include!("part_05_impl01_84.rs");
include!("part_05_impl01_85.rs");
include!("part_05_impl01_86.rs");
include!("part_05_impl01_87.rs");
include!("part_05_impl01_88.rs");
include!("part_05_impl01_89.rs");
include!("part_05_impl01_90.rs");
include!("part_05_impl01_91.rs");
include!("part_05_impl01_92.rs");
include!("part_05_impl01_93.rs");
include!("part_05_impl01_94.rs");
include!("part_05_impl01_95.rs");
include!("part_05_impl01_96.rs");
include!("part_05_impl01_97.rs");
include!("part_05_impl01_98.rs");
include!("part_05_impl01_99.rs");
include!("part_05_impl01_100.rs");
include!("part_05_impl01_101.rs");
include!("part_05_impl01_102.rs");
include!("part_05_impl01_103.rs");
include!("part_05_impl01_104.rs");
include!("part_05_impl01_105.rs");
include!("part_05_impl01_106.rs");
include!("part_05_impl01_107.rs");
include!("part_05_impl01_108.rs");
include!("part_05_impl01_109.rs");
include!("part_05_impl01_110.rs");
include!("part_05_impl01_111.rs");
include!("part_05_impl01_112.rs");
include!("part_05_impl01_113.rs");
include!("part_05_impl01_114.rs");
include!("part_05_impl01_115.rs");

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
