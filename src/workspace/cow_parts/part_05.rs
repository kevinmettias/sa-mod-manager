
impl LaunchWait
{
    fn is_waiting(self) -> bool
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
    let status = environment_status(game_root, profile_name)?;
    if !status.built
    {
        return build_environment(game_root, profile_name).map(Some);
    }
    if status.stale || is_recorded_in_earlier_form(game_root, profile_name)
    {
        return rebuild_environment(game_root, profile_name).map(Some);
    }
    return Ok(None);
}

/// Whether the environment's inputs revision was recorded in the earlier form,
/// which hashed the profile's launch settings too. It is current only until
/// the launch binds a save vault to the profile, so a launch rebuilds it
/// first, recording the revision that binding leaves alone.
fn is_recorded_in_earlier_form(game_root: &Path, profile_name: &str) -> bool
{
    let recorded = read_manifest(game_root, profile_name)
        .ok()
        .flatten()
        .and_then(|manifest| manifest.inputs_revision);
    let Some(recorded) = recorded else {
        return false;
    };
    return super::profile_inputs_revision(game_root, profile_name).is_ok_and(|current| current != recorded);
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
    super::special_k_local::ensure_for_launch(game_root, profile_name)?;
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
fn describe_verify(report: &CowVerifyReport) -> String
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

/// Unexpected content that can execute or change the running game, as opposed
/// to logs, caches and configuration a game legitimately creates.
fn is_unsafe_runtime_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    return matches!(
        extension,
        "exe"
            | "dll"
            | "asi"
            | "cs"
            | "cleo"
            | "sf"
            | "lua"
            | "vbs"
            | "js"
            | "bat"
            | "cmd"
            | "ps1"
            | "scr"
            | "cpl"
            | "ocx"
            | "sys"
            | "drv"
            | "msi"
    );
}

/// Files the game and its plugins rewrite during a normal session. A launch
/// appends to logs, writes crash dumps and saves settings, so hashing those
/// entries would make every successfully played environment fail the next
/// verification. They are still inventoried as unexpected content when
/// present; only their bytes are not an invariant.
fn is_volatile_environment_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    if matches!(extension, "log" | "dmp")
    {
        return true;
    }
    // Settings are saved by the program that reads them, during or after a
    // normal session: ReShade's ReShade.ini and preset, ENB's enbseries.ini,
    // ModLoader's modloader.ini, Saints Row 2's juiced.ini, a plugin's own
    // ini. Hashed, the first session that saved one stopped every later
    // launch. A loader proxy's ini stays an invariant: it decides what code
    // loads, and no session rewrites it.
    if extension == "ini"
    {
        return !is_loader_proxy_settings(&name);
    }
    return name == "debug.txt";
}

/// Whether an ini is a loader proxy's own settings, named after it: the
/// Ultimate ASI Loader as `dinput8.dll` reads `dinput8.ini`.
fn is_loader_proxy_settings(name: &str) -> bool
{
    let stem = name.strip_suffix(".ini").unwrap_or(name);
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|proxy| proxy.strip_suffix(".dll") == Some(stem));
}

pub(crate) fn environment_status(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowStatus, AppError>
{
    let manifest = read_manifest(game_root, profile_name)?;
    // A manifest written before profile hashes were recorded cannot prove the
    // profile still matches, so it is stale until rebuilt once.
    let profile_stale = manifest
        .as_ref()
        .map(|manifest| match manifest.profile_hash.as_deref()
        {
            Some(expected) => profile_manifest_hash(game_root, profile_name).is_ok()
                && !super::integrity::is_profile_manifest_current(game_root, profile_name, expected),
            None => true,
        })
        .unwrap_or(false);
    // Skips, winners, root overrides, patches, a mod's own config and the
    // ModLoader priorities change what a run deploys without changing the
    // profile hash above.
    let inputs_changed = manifest
        .as_ref()
        .and_then(|manifest| manifest.inputs_revision.as_deref())
        .is_some_and(|expected| {
            return super::profile_inputs_revision(game_root, profile_name).is_ok()
                && !super::is_profile_inputs_revision_current(game_root, profile_name, expected);
        });
    let now_version = current_game_version(game_root);
    let game_version_changed = manifest
        .as_ref()
        .and_then(|manifest| {
            manifest
                .game_version
                .as_deref()
                .zip(now_version.as_deref())
                .map(|(built, current)| built != current)
        })
        .unwrap_or(false)
        || manifest
            .as_ref()
            .and_then(|manifest| manifest.game_generation)
            .zip(current_game_generation(game_root))
            .is_some_and(|(built, current)| built != current);
    let stale = profile_stale || inputs_changed || game_version_changed;
    let write_isolated = manifest
        .as_ref()
        .map(|manifest| manifest.write_isolated || manifest.stats.base.linked == 0)
        .unwrap_or(false);
    return Ok(CowStatus {
        profile: profile_name.to_string(),
        // A manifest without its root is an interrupted build: not built, so
        // Play builds it (the build discards the leftover manifest).
        built: manifest.is_some() && has_environment_hold(game_root, profile_name),
        stale,
        game_version_changed,
        environment_root: environment_root(game_root, profile_name)
            .display()
            .to_string(),
        write_isolated,
        manifest,
    });
}

fn current_game_version(game_root: &Path) -> Option<String>
{
    let info = super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()?;
    let mut key = format!("{}:{}:{}", info.adapter, info.variant, info.display);
    if let Some(numeric) = info.numeric_version.as_deref()
    {
        key.push_str(&format!(":v{numeric}"));
    }
    if let Some(build) = info.build_id
    {
        key.push_str(&format!(":b{build}"));
    }
    return Some(key);
}

/// Identify the installed game version for the environment manifest. Only a
/// change between two recorded values counts, matching the game-update rule
/// used for mods.
fn current_game_generation(game_root: &Path) -> Option<u64>
{
    return super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()
        .map(|info| info.generation);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
    include!("sections/part_30.rs");
    include!("sections/part_31.rs");
    include!("sections/part_32.rs");
    include!("sections/part_33.rs");
    include!("sections/part_34.rs");
    include!("sections/part_35.rs");
    include!("sections/part_36.rs");
    include!("sections/part_37.rs");
    include!("sections/part_38.rs");
    include!("sections/part_39.rs");
    include!("sections/part_40.rs");
    include!("sections/part_41.rs");
    include!("sections/part_42.rs");
    include!("sections/part_43.rs");
    include!("sections/part_44.rs");
    include!("sections/part_45.rs");
    include!("sections/part_46.rs");
    include!("sections/part_47.rs");
    include!("sections/part_48.rs");
    include!("sections/part_49.rs");
    include!("sections/part_50.rs");
    include!("sections/part_51.rs");
    include!("sections/part_52.rs");
    include!("sections/part_53.rs");
    include!("sections/part_54.rs");
    include!("sections/part_55.rs");
    include!("sections/part_56.rs");
    include!("sections/part_57.rs");
}
