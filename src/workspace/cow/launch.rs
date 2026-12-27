//! Preparing and launching an environment's own game executable.

use super::{Serialize, log_error, log_info, acquire_run_lock, write_manifest_file, Path, CowBuildReport, CowBuildOptions, CowBuildProgress, AppError, environment_status, build_environment_with_options_and_progress, rebuild_environment_with_options_and_progress, read_manifest, verify_environment_fast, environment_root, state_directory, safe_name, read_profile_json, profile_online_policy, online_launch_gate, launch_game_executable_with_launcher, GameLaunch, ErrorContext, CowVerifyReport};
use crate::prelude::ensure_supported_install;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowLaunchReport
{
    pub(crate) profile: String,
    pub(crate) environment_root: String,
    pub(crate) pid: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exit_code: Option<i32>,
}

/// How many example paths an error message lists.
pub(super) const ERROR_SAMPLE_LIMIT: usize = 8;

/// Whether a launch holds the manager until the game exits.
#[derive(Clone, Copy)]
pub(crate) enum LaunchWait
{
    Wait,
    Detach,
}

impl LaunchWait
{
    pub(super) fn is_waiting(self) -> bool
    {
        return matches!(self, LaunchWait::Wait);
    }
}

/// Build the environment a launch needs: one never built is built, one gone
/// stale (the profile or the game changed since) is rebuilt, and a current one
/// is launched as it is (`None`). The UI's Play and `launch-active` prepare an
/// environment the same way.
pub(crate) fn prepare_environment_for_launch(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<CowBuildReport>, AppError>
{
    return prepare_environment_for_launch_with_progress(game_root, profile_name, None);
}

/// [`prepare_environment_for_launch`], reporting a build's progress: a build
/// copies the whole game where the volume cannot block-clone, minutes in which
/// a launch from Steam otherwise shows nothing.
pub(crate) fn prepare_environment_for_launch_with_progress(
    game_root: &Path,
    profile_name: &str,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<Option<CowBuildReport>, AppError>
{
    let status = environment_status(game_root, profile_name)?;
    if !status.built
    {
        return build_environment_with_options_and_progress(game_root, profile_name, CowBuildOptions::default(), progress)
            .map(Some);
    }
    if status.stale
    {
        return rebuild_environment_with_options_and_progress(game_root, profile_name, CowBuildOptions::default(), progress)
            .map(Some);
    }
    record_current_revision_form(game_root, profile_name)?;
    return Ok(None);
}

/// Whether preparing a launch builds or rebuilds the environment: it was never
/// built, or it has gone stale.
pub(crate) fn is_environment_build_due(game_root: &Path, profile_name: &str) -> bool
{
    return environment_status(game_root, profile_name).is_ok_and(|status| !status.built || status.stale);
}

/// Re-record an inputs revision recorded in the earlier form, which hashed the
/// profile's launch settings too. It still matches (the environment is not
/// stale), so the environment holds exactly what the profile deploys; but the
/// save vault a launch binds would make it stale part way through the launch.
/// The revision is not part of the recipe digest, so recording the current
/// form changes nothing the environment verifies against. Launches used to
/// rebuild the environment for this instead: a whole copy of the game, which
/// on a volume without block cloning took minutes with nothing on screen and
/// was stopped part way, leaving no environment at all.
fn record_current_revision_form(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let Some(mut manifest) = read_manifest(game_root, profile_name)? else {
        return Ok(());
    };
    let Some(recorded) = manifest.inputs_revision.clone() else {
        return Ok(());
    };
    let current = super::super::profile_inputs_revision(game_root, profile_name)?;
    if current == recorded
    {
        return Ok(());
    }
    let _lock = acquire_run_lock(game_root)?;
    manifest.inputs_revision = Some(current);
    write_manifest_file(game_root, profile_name, &manifest)?;
    log_info!("recorded the environment of `{profile_name}` in the current inputs revision form; it holds what the profile deploys");
    return Ok(());
}

/// Launch the environment's own executable. The environment must verify first,
/// so a tampered tree is never started. `wait` holds the manager until the game
/// exits (the usual play session); otherwise it reports the pid and returns.
pub(crate) fn launch_environment(
    game_root: &Path,
    profile_name: &str,
    wait: LaunchWait,
) -> Result<CowLaunchReport, AppError>
{
    return launch_environment_with_pid_hook(game_root, profile_name, wait, |_| Ok(()));
}

/// Launch the environment and invoke `on_spawn` with the game PID before
/// waiting. A managed save session uses this to persist process ownership
/// before the game can run; if the callback fails the child is terminated so an
/// untracked game cannot keep writing saves.
pub(crate) fn launch_environment_with_pid_hook(
    game_root: &Path,
    profile_name: &str,
    wait: LaunchWait,
    on_spawn: impl FnOnce(u32) -> Result<(), AppError>,
) -> Result<CowLaunchReport, AppError>
{
    let wait = wait.is_waiting();
    // Without the game's package the executable, the save folder and every
    // launch rule are unknown. The missing package is what to report then, not
    // the executable that cannot be found because of it.
    ensure_supported_install(game_root)?;
    let status = environment_status(game_root, profile_name)?;
    // Verified, a tree that was never built reads as one that "does not
    // verify: no file details".
    if !status.built
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built yet; build it with `environment build {profile_name}`"
        )));
    }
    if status.stale
    {
        let reason = if status.game_version_changed
        {
            "the installed game version changed"
        }
        else
        {
            "the profile changed"
        };
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is stale: {reason} since it was built; rebuild it before launching"
        )));
    }
    // A compatibility wrapper (Special K's local d3d9 install) is manager-owned
    // overlay state. Reinstall it before verification so a rebuild that
    // produced a fresh manifest is accepted, not rejected as an unexpected file.
    super::super::special_k_local::ensure_for_launch(game_root, profile_name)?;
    let verify = verify_environment_fast(game_root, profile_name)?;
    if !verify.ok
    {
        let detail = describe_verify(&verify);
        log_error!(
            "refused to launch environment `{profile_name}`: it does not verify: {detail}"
        );
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` does not verify: {detail}; run `environment verify \
             {profile_name}` and see the manager log for the full report"
        )));
    }
    let root = environment_root(game_root, profile_name);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    let mut launch_args = profile.launch_args.clone();
    let policy = profile_online_policy(game_root, profile_name)?;
    let online_launch_gate_value_2 = online_launch_gate(game_root, profile_name, policy);
    launch_args.extend(online_launch_gate_value_2?);
    let mut child = launch_game_executable_with_launcher(GameLaunch {
        game_root: &root,
        variant: profile.variant.as_deref(),
        launcher: profile.launch_executable.as_deref(),
        args: &launch_args,
        env: &profile.launch_env,
    })?;
    let pid = child.id();
    if let Err(err) = on_spawn(pid)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err.context(format!(
            "record ownership of the launched game process {pid}"
        )));
    }
    let exit_code = if wait
    {
        let status = child
            .wait()
            .with_context(|| format!("wait for game process {pid}"))?;
        status.code()
    }
    else
    {
        None
    };
    return Ok(CowLaunchReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        pid,
        exit_code,
    });
}

/// The file-level reason an environment failed verification, short enough for
/// a launch error and specific enough to name the first paths at fault.
pub(super) fn describe_verify(report: &CowVerifyReport) -> String
{
    let mut parts = Vec::new();
    let mut add = |label: &str, items: &[String]|
    {
        if items.is_empty()
        {
            return;
        }
        let shown = items.iter().take(ERROR_SAMPLE_LIMIT).cloned().collect::<Vec<_>>().join(", ");
        let remainder = items.len().saturating_sub(ERROR_SAMPLE_LIMIT);
        if remainder == 0
        {
            parts.push(format!("{label}: {shown}"));
        }
        else
        {
            parts.push(format!("{label}: {shown} (+{remainder} more)"));
        }
    };
    add("missing", &report.missing);
    add("changed", &report.changed);
    add("unsafe unexpected", &report.unsafe_unexpected);
    if parts.is_empty()
    {
        return "no file details".to_string();
    }

    return parts.join("; ");
}
