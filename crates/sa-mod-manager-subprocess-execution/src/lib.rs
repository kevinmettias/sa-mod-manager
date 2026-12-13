//! External-tool invocation primitives extracted for reuse by XVPE.
#![doc = include_str!("../docs/api/lib.md")]


// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;


/// One configured external program invocation.
#[derive(Clone, Debug)]
pub struct Tool
{
    program: PathBuf,
    args: Vec<OsString>,
    envs: Vec<(OsString, OsString)>,
    stderr_null: bool,
}

impl Tool
{
    /// Create an invocation of `program` with no arguments or environment overrides.
    pub fn new(program: impl Into<PathBuf>) -> Self
    {
        return Self {
            program: program.into(),
            args: Vec::new(),
            envs: Vec::new(),
            stderr_null: false,
        };
    }

    /// Append one command-line argument.
    pub fn arg(mut self, argument: impl AsRef<OsStr>) -> Self
    {
        self.args.push(argument.as_ref().to_os_string());
        return self;
    }

    /// Set one environment variable for the child process.
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self
    {
        self.envs
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        return self;
    }

    /// Discard stderr instead of piping it.
    #[doc = include_str!("../docs/api/stderr_null.md")]
    pub fn stderr_null(mut self) -> Self
    {
        self.stderr_null = true;
        return self;
    }

    /// Start the tool with stdout piped (and stderr piped unless null).
    #[doc = include_str!("../docs/api/spawn.md")]
    pub fn spawn(&self) -> std::io::Result<Child>
    {
        return self.command().spawn();
    }

    /// Run the tool to completion and collect its output.
    #[doc = include_str!("../docs/api/output.md")]
    pub fn output(&self) -> std::io::Result<Output>
    {
        return self.command().output();
    }

    fn command(&self) -> Command
    {
        #[cfg(windows)]
        use std::os::windows::process::CommandExt;
        use std::process::{Child, Command, Output, Stdio};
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
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        return command;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::io::Read;

    #[test]
    fn captures_output_without_a_console_window()
    {
        #[cfg(windows)]
        let tool = Tool::new("cmd.exe").arg("/C").arg("echo hello");
        #[cfg(not(windows))]
        let tool = Tool::new("sh").arg("-c").arg("printf hello");
        let output = tool.output().expect("run the fixture command");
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
        let mut child = tool.spawn().expect("the test tool names a program present on this machine");
        let mut text = String::new();
        child
            .stdout
            .take()
            .expect("spawn above requests piped stdout, so the pipe is present")
            .read_to_string(&mut text)
            .expect("the piped stdout was opened above and stays readable");
        let output = child.wait_with_output().expect("the spawned test process was waited on exactly once");
        assert!(output.status.success());
        assert_eq!(text.trim_end(), "streamed");

        let missing = Tool::new("definitely-not-a-real-tool-xyz").output();
        assert!(missing.is_err());
    }
}
