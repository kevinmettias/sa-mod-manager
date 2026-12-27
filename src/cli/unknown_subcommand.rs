//! What to say to a subcommand that does not exist: the ones that do, as the
//! help table names them, so that no second list can fall behind.

use crate::prelude::AppError;
use super::usage_text::{COMMAND_USAGE_LINES, command_line_name};

pub(super) fn unknown_subcommand(command: &str, given: &str) -> AppError
{
    let known = subcommands_of(command);
    let near = known.iter().find(|name| return !given.is_empty() && (given.starts_with(**name) || name.starts_with(given)));
    let known_ones = known.join(", ");
    return AppError::CommandLine(match near
    {
        Some(name) => format!("unknown {command} subcommand `{given}`; did you mean `{name}`? There are {known_ones}"),
        None => format!("unknown {command} subcommand `{given}`; there are {known_ones}"),
    });
}

/// The words that may follow a command, in the order of the help.
fn subcommands_of(command: &str) -> Vec<&'static str>
{
    let mut names: Vec<&str> = Vec::new();
    for line in COMMAND_USAGE_LINES.iter().filter(|line| return command_line_name(line) == command)
    {
        let after = line.split_whitespace().nth(1).unwrap_or_default();
        for name in after.trim_matches(['[', ']']).split('|')
        {
            let is_word = !name.is_empty() && name.chars().all(|letter| return letter.is_ascii_lowercase() || letter == '-') && !name.starts_with('-');
            if is_word && !names.contains(&name)
            {
                names.push(name);
            }
        }
    }
    return names;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_wrong_subcommand_is_answered_with_all_that_the_help_names()
    {
        let told = unknown_subcommand("saves", "presets").to_string();
        assert!(told.contains("unknown saves subcommand `presets`; did you mean `preset`?"), "{told}");
        for name in ["discover", "policy", "patch", "mark", "session"]
        {
            assert!(told.contains(name), "{name}: {told}");
        }
        assert!(!told.contains('<') && !told.contains('['), "only words: {told}");
        let told = unknown_subcommand("mod", "zzz").to_string();
        assert!(told.contains("`zzz`; there are list, info") && told.contains("rollback"), "{told}");
    }
}
