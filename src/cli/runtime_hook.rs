//! `runtime-hook`: run the cooperative external game hook.

use crate::prelude::{AppError, PathBuf, run_runtime_hook, RuntimeHookConfig, safe_name};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH};

pub(super) const DEFAULT_HEARTBEAT_SECS: u64 = 5;

pub(super) fn handle_runtime_hook_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut adapter: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut pid: Option<u32> = None;
    let mut save_roots = Vec::new();
    let mut once = false;
    let mut heartbeat_secs = DEFAULT_HEARTBEAT_SECS;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--once" => once = true,
            "--game-root" | GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            "--adapter" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--adapter requires a name"));
                };
                adapter = Some(value);
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            "--pid" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--pid requires a process id"));
                };
                pid = Some(value.parse::<u32>().map_err(|err| {
                    usage_error(&format!("--pid requires an integer process id: {err}"))
                })?);
            }
            "--heartbeat-secs" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--heartbeat-secs requires a number"));
                };
                heartbeat_secs = value.parse::<u64>().map_err(|err| {
                    usage_error(&format!("--heartbeat-secs requires a positive integer: {err}"))
                })?;
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                save_roots.push(PathBuf::from(value));
            }
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let adapter = adapter.ok_or_else(|| {
        usage_error("runtime-hook needs --adapter <name>")
    })?;
    let pid = pid.ok_or_else(|| {
        usage_error("runtime-hook needs --pid <game-process-id>")
    })?;
    if save_roots.is_empty()
    {
        return Err(usage_error(
            "runtime-hook needs at least one --save-root <path>",
        ));
    }
    println!(
        "runtime hook registered for {} (pid {pid}){}",
        adapter,
        if once { " (one poll)" } else { "" }
    );
    return run_runtime_hook(RuntimeHookConfig {
        game_root,
        adapter,
        profile,
        pid,
        save_roots,
        once,
        heartbeat_secs,
    });
}
