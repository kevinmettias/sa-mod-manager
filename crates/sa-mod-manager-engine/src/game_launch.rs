use crate::prelude::*;

mod install_guard;
mod executable_resolution;
mod process_identity;
mod launcher_handoff;
mod external_tool;
mod launcher_exit;
mod hang_capture;
mod crash_dumps;
mod compatibility_modes;
mod crash_report;
mod crash_history;
mod focus_watch;
mod play_signal;
mod program_memory;
mod front_window;

pub use self::install_guard::ensure_supported_install;
pub use self::executable_resolution::{game_executable_path, game_executable_path_for_launch, game_executable_path_for_variant};
pub use self::process_identity::{is_program_running_as, program_image_name, program_start_ticks, current_program_start_ticks};
pub use self::launcher_handoff::{wait_for_handed_off_game, running_install_programs, install_running_since, handoff_grace, is_ended_quickly, is_crash_exit};
#[cfg(test)]
pub(crate) use self::launcher_handoff::{quick_exit_for, quick_exit_window};
pub(crate) use self::launcher_handoff::is_in_folder;
pub use self::external_tool::launch_external_tool_from_arguments;
pub use self::launcher_exit::{STOP_WITH_PID_VARIABLE, end_game_when_launcher_exits, has_launcher_exited};
pub use self::hang_capture::capture_hung_game;
pub use self::crash_dumps::{
    CrashDumpSetting, crash_dump_folder, crash_dump_settings, disable_crash_dumps, enable_crash_dumps, game_program_names,
};
pub(crate) use self::crash_dumps::expand_environment;
pub use self::crash_report::{CrashSummary, crash_in_words, report_crash_since};
pub use self::crash_history::{CrashFiles, CrashedIn, RecordedCrash, recorded_crashes, way_to_crash};
pub use self::crash_report::callers::{CallPlace, CallRing, CrashWay};
pub use self::compatibility_modes::{CompatibilityMode, compatibility_modes, put_back as put_compatibility_modes_back, take_away as take_compatibility_mode_away, taken_away as compatibility_modes_taken_away};
pub use self::focus_watch::watch_game_focus;
pub use self::program_memory::RunningGame;
pub use self::front_window::{bring_install_to_front, is_behind_front_window, is_install_minimized};
pub use self::play_signal::{ask_launcher_to_play, is_play_awaited};

/// Launch with an explicit launcher preference (profile > CLI > config is
/// resolved by the caller). The launcher may be an absolute path or a name under
/// the install/game root, e.g. `PlayGTAIV.exe`.
/// One game launch: the install root, the variant and launcher to use, and the
/// arguments and environment to pass.
pub struct GameLaunch<'a>
{
    pub game_root: &'a Path,
    pub variant: Option<&'a str>,
    pub launcher: Option<&'a str>,
    pub args: &'a [String],
    pub env: &'a BTreeMap<String, String>,
}

/// A fully resolved launch: the executable path, final arguments and merged
/// environment. Built-in `exe` launches keep the request's arguments and
/// environment; a package-contributed launch strategy's plugin may choose the
/// program and adjust them, validated by the host before anything spawns.
#[derive(Debug)]
pub(crate) struct ResolvedLaunch
{
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// Resolve a launch request through the game's selected launch strategy.
pub(crate) fn resolve_game_launch(request: GameLaunch<'_>) -> Result<ResolvedLaunch, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        args,
        env,
    } = request;
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(crate::game::LaunchStrategy::Custom(strategy_text)) = context.launch_strategy()
    {
        let strategy_id = parse_selected_strategy_id(&strategy_text)?;
        return invoke_custom_launch(
            &context,
            game_root,
            &strategy_id,
            variant,
            launcher,
            args,
            env,
        );
    }
    let executable = game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    })?;
    return Ok(ResolvedLaunch {
        executable,
        args: args.to_vec(),
        env: env.clone(),
    });
}

/// Resolve the executable program a package-contributed launch strategy
/// selects, using an empty request for callers that only need the program
/// path (preflight, save-session boundaries, executable discovery).
pub(crate) fn custom_launch_executable(
    context: &crate::game::GameContext,
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<PathBuf, AppError>
{
    let Some(crate::game::LaunchStrategy::Custom(strategy_text)) = context.launch_strategy()
    else
    {
        return Err(AppError::Usage(
            "no package-contributed launch strategy is selected".to_string(),
        ));
    };
    let strategy_id = parse_selected_strategy_id(&strategy_text)?;
    let empty = Vec::new();
    let environment = BTreeMap::new();
    let resolved = invoke_custom_launch(
        context,
        game_root,
        &strategy_id,
        variant,
        launcher,
        &empty,
        &environment,
    )?;
    return Ok(resolved.executable);
}

fn parse_selected_strategy_id(text: &str) -> Result<StrategyId, AppError>
{
    return StrategyId::parse(text).map_err(|reason| {
        AppError::Usage(format!("launch strategy `{text}`: {reason}"))
    });
}

fn invoke_custom_launch(
    context: &crate::game::GameContext,
    game_root: &Path,
    strategy_id: &StrategyId,
    variant: Option<&str>,
    launcher: Option<&str>,
    args: &[String],
    env: &BTreeMap<String, String>,
) -> Result<ResolvedLaunch, AppError>
{
    let plugin = context
        .strategy_plugin(StrategyConcern::Launch, strategy_id)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "launch strategy `{strategy_id}` has no plugin declared for the launch concern"
            ))
        })?;
    return resolve_launch_with_plugin(
        plugin,
        game_root,
        strategy_id,
        variant,
        launcher,
        args,
        env,
    );
}

fn resolve_launch_with_plugin(
    plugin: &crate::capabilities::package_store::ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &StrategyId,
    variant: Option<&str>,
    launcher: Option<&str>,
    args: &[String],
    env: &BTreeMap<String, String>,
) -> Result<ResolvedLaunch, AppError>
{
    if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolveLaunch)
    {
        return Err(AppError::Usage(format!(
            "launch strategy `{strategy_id}` plugin `{}` does not declare `resolve_launch`",
            plugin.id
        )));
    }
    let payload = serde_json::json!({
        "strategy": strategy_id.as_str(),
        "variant": variant,
        "launcher": launcher,
        "args": args,
        "env": env,
    });
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        game_root,
        crate::capabilities::PluginOperation::ResolveLaunch.id(),
        &payload,
    )?;
    let program_text = response
        .get("program")
        .or_else(|| response.get("executable"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "plugin `{}` returned no launch program for strategy `{strategy_id}`",
                plugin.id
            ))
        })?;
    let trimmed = program_text.trim();
    let relative = crate::parsing::path_from_package_root(trimmed).map_err(|reason| {
        AppError::Usage(format!(
            "plugin `{}` launch program `{program_text}`: {reason}",
            plugin.id
        ))
    })?;
    if relative.as_os_str().is_empty()
        || relative.components().any(|component| {
            matches!(
                component,
                std::path::Component::Prefix(_) | std::path::Component::RootDir
            )
        })
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` launch program `{program_text}` must be a game-relative executable",
            plugin.id
        )));
    }
    let executable = game_root.join(&relative);
    if !executable.is_file()
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` launch program `{program_text}` is not a file under {}",
            plugin.id,
            game_root.display()
        )));
    }
    let final_args = match response.get("args")
    {
        None | Some(serde_json::Value::Null) => args.to_vec(),
        Some(value) =>
        {
            let Some(array) = value.as_array() else
            {
                return Err(AppError::Usage(format!(
                    "plugin `{}` launch args must be an array of strings",
                    plugin.id
                )));
            };
            let mut resolved = Vec::with_capacity(array.len());
            for item in array
            {
                let Some(text) = item.as_str() else
                {
                    return Err(AppError::Usage(format!(
                        "plugin `{}` launch args must be an array of strings",
                        plugin.id
                    )));
                };
                resolved.push(text.to_string());
            }
            resolved
        }
    };
    let mut final_env = env.clone();
    match response.get("env")
    {
        None | Some(serde_json::Value::Null) => {}
        Some(value) =>
        {
            let Some(object) = value.as_object() else
            {
                return Err(AppError::Usage(format!(
                    "plugin `{}` launch env must be an object of strings",
                    plugin.id
                )));
            };
            for (key, item) in object
            {
                let Some(text) = item.as_str() else
                {
                    return Err(AppError::Usage(format!(
                        "plugin `{}` launch env value for `{key}` must be a string",
                        plugin.id
                    )));
                };
                final_env.insert(key.clone(), text.to_string());
            }
        }
    }
    return Ok(ResolvedLaunch {
        executable,
        args: final_args,
        env: final_env,
    });
}

pub fn launch_game_executable_with_launcher(
    request: GameLaunch<'_>,
) -> Result<std::process::Child, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        ..
    } = request;
    let resolved = resolve_game_launch(request)?;
    validate_launch(
        game_root,
        &resolved.executable,
        variant,
        launcher,
        &resolved.args,
    )?;
    let child = Command::new(&resolved.executable)
        .current_dir(game_root)
        .args(&resolved.args)
        .envs(&resolved.env)
        .spawn()?;
    return Ok(child);
}

/// Let package-declared executable plugins validate a launch before the game
/// process starts.
pub fn validate_launch(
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
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateLaunch)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateLaunch.id(),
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

/// The name and the number of every program that runs.
pub(crate) fn running_program_names() -> Vec<(String, u32)>
{
    #[cfg(windows)]
    return self::winproc::running_programs();
    #[cfg(not(windows))]
    return Vec::new();
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod launch_plugin_tests;
#[cfg(all(test, windows))]
mod running_program_tests;
