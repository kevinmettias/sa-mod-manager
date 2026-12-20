use crate::prelude::*;

mod install_guard;
mod executable_resolution;
mod process_identity;
mod launcher_handoff;
mod external_tool;
mod launcher_exit;
mod hang_capture;

pub(crate) use self::install_guard::ensure_supported_install;
pub(crate) use self::executable_resolution::{game_executable_path, game_executable_path_for_launch, game_executable_path_for_variant};
pub(crate) use self::process_identity::{is_program_running_as, program_image_name, program_start_ticks, current_program_start_ticks};
pub(crate) use self::launcher_handoff::{wait_for_handed_off_game, running_install_programs, handoff_grace, is_ended_quickly, is_crash_exit};
#[cfg(test)]
pub(crate) use self::launcher_handoff::{quick_exit_for, quick_exit_window};
pub(crate) use self::external_tool::launch_external_tool_from_arguments;
pub(crate) use self::launcher_exit::{STOP_WITH_PID_VARIABLE, end_game_when_launcher_exits, has_launcher_exited};
pub(crate) use self::hang_capture::capture_hung_game;

/// Launch with an explicit launcher preference (profile > CLI > config is
/// resolved by the caller). The launcher may be an absolute path or a name under
/// the install/game root, e.g. `PlayGTAIV.exe`.
/// One game launch: the install root, the variant and launcher to use, and the
/// arguments and environment to pass.
pub(crate) struct GameLaunch<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) variant: Option<&'a str>,
    pub(crate) launcher: Option<&'a str>,
    pub(crate) args: &'a [String],
    pub(crate) env: &'a BTreeMap<String, String>,
}

pub(crate) fn launch_game_executable_with_launcher(
    request: GameLaunch<'_>,
) -> Result<std::process::Child, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        args,
        env,
    } = request;
    let executable = game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    })?;
    validate_launch(game_root, &executable, variant, launcher, args)?;
    let child = Command::new(&executable)
        .current_dir(game_root)
        .args(args)
        .envs(env)
        .spawn()?;
    return Ok(child);
}

/// Let package-declared executable plugins validate a launch before the game
/// process starts.
pub(crate) fn validate_launch(
    game_root: &Path,
    executable: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
    args: &[String],
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_launch_with_plugins(
        &spec.plugins,
        game_root,
        executable,
        variant,
        launcher,
        args,
    );
}

fn validate_launch_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    executable: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
    args: &[String],
) -> Result<(), AppError>
{
    let executable_name = executable
        .strip_prefix(game_root)
        .unwrap_or(executable)
        .display()
        .to_string()
        .replace('\\', "/");
    let payload = serde_json::json!({
        "executable": executable_name,
        "variant": variant,
        "launcher": launcher,
        "args": args,
    });
    for plugin in plugins
    {
        if !plugin
            .operations
            .iter()
            .any(|operation| operation == "validate_launch")
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            "validate_launch",
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid launch verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the launch: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Minimal, dependency-free FFI to `kernel32` for process liveness and the
/// creation-time fingerprint used to detect PID reuse. Declared inline rather
/// than pulling in the `windows`/`winapi` crates, matching this project's
/// deliberately small dependency set.
#[cfg(windows)]
mod winproc;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod launch_plugin_tests;
