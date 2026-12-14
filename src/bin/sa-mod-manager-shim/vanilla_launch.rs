//! The No mods choice: starting the game unmodded inside a kill-on-close job.

use std::process::Command;
use super::{Configuration, ResolvedCommand, JobGuard, fail, append_log};

pub(super) fn run_vanilla(configuration: &Configuration, resolved: &ResolvedCommand) -> i32
{
    let _job = JobGuard::new().ok();
    let mut command = Command::new(&resolved.executable);
    command
        .args(&resolved.arguments)
        .current_dir(&configuration.game_root);
    let mut child = match command.spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return fail(Some(configuration), &format!(
                "could not start {}: {error}",
                resolved.executable.display()
            ));
        }
    };
    if let Some(job) = _job.as_ref()
    {
        job.assign(child.id());
    }
    append_log(&format!("game started as process {}", child.id()));
    let started = std::time::Instant::now();
    return match child.wait()
    {
        Ok(status) =>
        {
            let code = status.code().unwrap_or(1);
            append_log(&format!(
                "game exited with {code} after {}s",
                started.elapsed().as_secs()
            ));
            code
        }
        Err(error) =>
        {
            fail(Some(configuration), &format!("the game process could not be waited for: {error}"))
        }
    };
}
