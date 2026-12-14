//! A shell-ready `compose` command line for picks the UI copies, with argument quoting.


/// One shell-ready `compose` command taking the given targets from one mod in
/// the named profile: each target becomes a `--take` with shell quoting, so the
/// text the UI copies is exactly what the CLI parses back.
pub(crate) fn compose_command_line(
    targets: &[String],
    from_mod: &str,
    profile: &str,
    skips: &[String],
) -> String
{
    let mut parts = vec!["compose <output-dir>".to_string()];
    for target in targets
    {
        parts.push(format!("--take {}", quote_argument(target)));
    }
    parts.push(format!("--from {}", quote_argument(from_mod)));
    parts.push(format!("--profile {}", quote_argument(profile)));
    for skip in skips
    {
        parts.push(format!("--skip {}", quote_argument(skip)));
    }
    return parts.join(" ");
}

/// Quote one argument for a shell command line when it needs it; real mod
/// folders contain spaces, and a copied command must survive paste unchanged.
pub(super) fn quote_argument(argument: &str) -> String
{
    let needs_quotes = argument
        .chars()
        .any(|character| character.is_whitespace() || character == '"');
    if !needs_quotes
    {
        return argument.to_string();
    }
    let escaped = argument.replace('"', "\\\"");
    return format!("\"{escaped}\"");
}
