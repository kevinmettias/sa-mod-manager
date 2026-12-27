//! The shared log every game folder writes to: commands that failed, panics and automatic recoveries, in one file beside the user config where they can be read without copying them out of a dialog.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::*;
use std::io::Write;

/// The shared log's file name inside [`shared_log_directory`].
pub(crate) const SHARED_LOG_FILE: &str = "errors.log";

/// The environment variable that moves the shared logs (tests point it at a
/// fixture so a run never writes into the owner's logs).
pub(crate) const LOG_DIRECTORY_VARIABLE: &str = "SA_MOD_MANAGER_LOG_DIR";

/// Where the logs every game folder shares are kept: `SA_MOD_MANAGER_LOG_DIR`
/// when it is set, else `logs` beside the user config
/// (`%APPDATA%\sa-mod-manager\logs`). The Steam launch shim writes its own log
/// into the same folder.
pub fn shared_log_directory() -> Option<PathBuf>
{
    if let Some(explicit) = std::env::var_os(LOG_DIRECTORY_VARIABLE).filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(explicit));
    }
    if !are_the_persons_folders_in_use()
    {
        return Some(std::env::temp_dir().join("sa-mod-manager-unit-test-logs"));
    }
    return crate::settings::manager_config_directory().map(|directory| directory.join("logs"));
}

/// Record a problem in the shared log. `kind` names it (`failed`,
/// `panicked`, `recovered`) and `message` says what happened. As with the
/// rest of logging, a write that fails is dropped rather than failing the
/// command that was reporting.
pub(crate) fn record_shared_problem(kind: &str, message: &str)
{
    let Some(directory) = shared_log_directory() else {
        return;
    };
    let path = directory.join(SHARED_LOG_FILE);
    let entry = shared_entry(kind, message);
    append_shared_entry(&path, &entry);
}

/// Record a command that failed, with the command line that ran it.
pub fn record_command_failure(error: &AppError)
{
    let arguments: Vec<String> = std::env::args().collect();
    record_shared_problem("failed", &format!("{}\n{error}", command_line(&arguments)));
}

/// Record a panic in the shared log as well as on stderr, so a crash leaves
/// the same trail a failed command does. That the reader of the output went
/// away, as `head` does after its lines, ends the command and is no crash.
pub fn install_panic_recorder()
{
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if is_closed_output(&info.to_string())
        {
            return;
        }
        let arguments: Vec<String> = std::env::args().collect();
        record_shared_problem("panicked", &format!("{}\n{info}", command_line(&arguments)));
        previous(info);
    }));
}

/// Whether a panic only says that nobody reads the output any more: a broken
/// pipe is 32 on Unix, and 109 or 232 on Windows.
fn is_closed_output(panic: &str) -> bool
{
    let is_printing = panic.contains("failed printing to stdout") || panic.contains("failed printing to stderr");
    return is_printing && ["(os error 32)", "(os error 109)", "(os error 232)"].iter().any(|code| return panic.contains(code));
}

/// The command line as one line, with the value of any password argument
/// replaced: archive passwords are never written anywhere.
pub(crate) fn command_line(arguments: &[String]) -> String
{
    let mut words = Vec::with_capacity(arguments.len());
    let mut hide_next = false;
    for argument in arguments
    {
        if hide_next
        {
            words.push("<hidden>".to_string());
            hide_next = false;
            continue;
        }
        let is_password = argument.to_ascii_lowercase().starts_with("--password");
        if is_password && let Some((flag, _)) = argument.split_once('=')
        {
            words.push(format!("{flag}=<hidden>"));
            continue;
        }
        hide_next = is_password;
        words.push(quoted_word(argument));
    }
    return words.join(" ");
}

fn quoted_word(argument: &str) -> String
{
    if argument.is_empty() || argument.contains(char::is_whitespace)
    {
        return format!("\"{argument}\"");
    }
    return argument.to_string();
}

/// One entry: a stamped header line, then the message indented beneath it so
/// a multi-line error stays one readable block.
pub fn shared_entry(kind: &str, message: &str) -> String
{
    let mut entry = format!("{} pid {} {kind}\n", human_datetime(unix_now()), std::process::id());
    for line in message.lines()
    {
        entry.push_str("    ");
        entry.push_str(line);
        entry.push('\n');
    }
    return entry;
}

/// Append an entry, rotating the file first once it passes the log size limit.
pub(crate) fn append_shared_entry(path: &Path, entry: &str)
{
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return;
    }
    super::has_rotated_if_over_limit(path, super::MAX_LOG_BYTES);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path)
        && file.write_all(entry.as_bytes()).is_err()
    {
        eprintln!("WARN: could not write the shared log {}", path.display());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_reader_that_went_away_is_no_crash()
    {
        let closed = "panicked at stdio.rs:1209:9:\nfailed printing to stdout: The pipe is being closed. (os error 232)";
        assert!(is_closed_output(closed));
        assert!(is_closed_output("failed printing to stdout: Broken pipe (os error 32)"));
        assert!(!is_closed_output("failed printing to stdout: No space left on device (os error 28)"), "a full disk is told");
        assert!(!is_closed_output("index out of bounds (os error 32)"));
    }

    #[test]
    fn an_entry_keeps_a_multi_line_error_together_under_its_header()
    {
        let entry = shared_entry("failed", "sa-mod-manager launch-active\nusage error: busy");
        let mut lines = entry.lines();
        let header = lines.next().fixture("the header line");
        assert!(header.ends_with("failed"), "{entry}");
        assert!(header.contains(&format!("pid {}", std::process::id())), "{entry}");
        assert_eq!(lines.next(), Some("    sa-mod-manager launch-active"));
        assert_eq!(lines.next(), Some("    usage error: busy"));
    }

    #[test]
    fn a_password_argument_never_reaches_the_log()
    {
        let arguments: Vec<String> = [
            "sa-mod-manager",
            "import",
            "E:\\Mods\\a b.7z",
            "--password",
            "hunter2",
            "--password-file=secret.txt",
        ]
        .iter()
        .map(|word| (*word).to_string())
        .collect();
        let line = command_line(&arguments);
        assert!(!line.contains("hunter2"), "{line}");
        assert!(!line.contains("secret.txt"), "{line}");
        assert!(line.contains("\"E:\\Mods\\a b.7z\""), "{line}");
        assert!(line.contains("--password <hidden>"), "{line}");
        assert!(line.contains("--password-file=<hidden>"), "{line}");
    }

    #[test]
    fn entries_are_appended_in_order()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-shared-log-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = root.join("logs").join(SHARED_LOG_FILE);
        let first_entry = shared_entry("failed", "first");
        let second_entry = shared_entry("recovered", "second");
        append_shared_entry(&path, &first_entry);
        append_shared_entry(&path, &second_entry);
        let text = fs::read_to_string(&path).fixture("read the shared log");
        let first = text.find("    first").fixture("first entry");
        let second = text.find("    second").fixture("second entry");
        assert!(first < second, "{text}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
