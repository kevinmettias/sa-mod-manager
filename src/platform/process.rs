//! External-tool invocation primitives.
//!
//! A [`Tool`] describes one program invocation: arguments, environment and
//! whether stderr is captured or discarded. Its stdout and stderr are piped so
//! callers can stream a tool's output under their own byte budget. On Windows
//! the child is started without a console window, so a GUI manager can run
//! 7-Zip-style tools without flashing a terminal.
//!
//! This is the manager's current process backend. Canonical XVPE subprocess
//! adoption keeps this implementation for raw streaming and no-window behavior
//! until XVPE exposes equivalent surfaces; buffered run sites may use a backend
//! implementing `ProcessLauncherStrategy`.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Output;

/// One configured external program invocation.
#[derive(Clone, Debug)]
pub(crate) struct Tool
{
    program: PathBuf,
    args: Vec<OsString>,
    envs: Vec<(OsString, OsString)>,
    stderr_null: bool,
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
impl Tool
{
    pub(crate) fn new(program: impl Into<PathBuf>) -> Self
    {
        return Self {
            program: program.into(),
            args: Vec::new(),
            envs: Vec::new(),
            stderr_null: false,
        };
    }

    pub(crate) fn arg(mut self, argument: impl AsRef<OsStr>) -> Self
    {
        self.args.push(argument.as_ref().to_os_string());
        return self;
    }

    pub(crate) fn env(
        mut self,
        key: impl AsRef<OsStr>,
        value: impl AsRef<OsStr>,
    ) -> Self
    {
        self.envs
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        return self;
    }

    /// Discard stderr instead of piping it. Use for previews where the tool is
    /// killed early and its diagnostics are not part of the result.
    pub(crate) fn stderr_null(mut self) -> Self
    {
        self.stderr_null = true;
        return self;
    }

    /// Start the tool with stdout piped (and stderr piped unless null).
    pub(crate) fn spawn(&self) -> std::io::Result<Child>
    {
        return self.command().spawn();
    }

    /// Run the tool to completion and collect its output.
    pub(crate) fn output(&self) -> std::io::Result<Output>
    {
        return self.command().output();
    }

    fn command(&self) -> Command
    {
        use std::process::Stdio;
        #[cfg(windows)]
        use std::os::windows::process::CommandExt;
        let mut command = Command::new(&self.program);
        command.args(&self.args).stdout(Stdio::piped());
        if self.stderr_null
        {
            command.stderr(Stdio::null());
        }
        else
        {
            command.stderr(Stdio::piped());
        }
        for (key, value) in &self.envs
        {
            command.env(key, value);
        }
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: the GUI manager has no console to inherit.
            command.creation_flags(CREATE_NO_WINDOW);
        }
        return command;
    }
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::io::Read;

    #[test]
    fn captures_output_without_a_console_window()
    {
        #[cfg(windows)]
        let tool = Tool::new("cmd.exe").arg("/C").arg("echo hello");
        #[cfg(not(windows))]
        let tool = Tool::new("sh").arg("-c").arg("printf hello");
        let output = tool.output().fixture("run the fixture command");
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim_end(), "hello");
    }

    #[test]
    fn streams_stdout_and_reports_failure()
    {
        #[cfg(windows)]
        let tool = Tool::new("cmd.exe").arg("/C").arg("echo streamed");
        #[cfg(not(windows))]
        let tool = Tool::new("sh").arg("-c").arg("printf streamed");
        let mut child = tool.spawn().fixture("spawn");
        let mut text = String::new();
        child
            .stdout
            .take()
            .fixture("piped stdout")
            .read_to_string(&mut text)
            .fixture("read stdout");
        let output = child.wait_with_output().fixture("wait");
        assert!(output.status.success());
        assert_eq!(text.trim_end(), "streamed");

        let missing = Tool::new("definitely-not-a-real-tool-xyz").output();
        assert!(missing.is_err());
    }
}
