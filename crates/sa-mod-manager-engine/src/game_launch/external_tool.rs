//! Starting a user-configured external tool (MO2 executables) from its own folder, detached from the game launch lifecycle.

use super::{Path, AppError, Command};
use std::process::Stdio;

/// Launch a user-configured external tool (MO2's "executables"): spawn it from
/// its own directory so relative resources resolve, and detach — unlike the
/// game, tools are not materialized, watched, or cleaned up.
pub fn launch_external_tool_from_arguments(
    path: &Path,
    args: &[String],
) -> Result<std::process::Child, AppError>
{
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "tool executable not found: {}",
            path.display()
        )));
    }
    let working_dir = path.parent().unwrap_or_else(|| Path::new("."));
    #[cfg(windows)]
    super::winproc::keep_own_output();
    let child = Command::new(path)
        .current_dir(working_dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    return Ok(child);
}
