//! Quoting launch arguments the way Windows splits a command line, for the provider's single argument string.


/// The argument string the VFS provider starts the game with. The provider
/// takes the arguments as one string, so each is quoted the way Windows splits
/// a command line (`CommandLineToArgvW`): joined with spaces, `-mod` and
/// `Real Skybox` reached the game as three arguments.
#[cfg(windows)]
pub(super) fn provider_arguments(arguments: &[String]) -> Option<String>
{
    if arguments.is_empty()
    {
        return None;
    }
    let quoted: Vec<String> = arguments.iter().map(|argument| quote_windows_argument(argument)).collect();
    return Some(quoted.join(" "));
}

/// One argument as Windows reads it back. An argument that is empty or holds
/// whitespace or a quote is wrapped in quotes; inside them a quote is escaped,
/// and the backslashes before a quote (or the closing quote) are doubled, since
/// only there do backslashes escape anything.
#[cfg(windows)]
pub(super) fn quote_windows_argument(argument: &str) -> String
{
    let needs_quotes = argument.is_empty()
        || argument
            .chars()
            .any(|character| matches!(character, ' ' | '\t' | '\n' | '\u{b}' | '"'));
    if !needs_quotes
    {
        return argument.to_string();
    }
    let mut quoted = String::from("\"");
    let mut backslashes = String::new();
    for character in argument.chars()
    {
        match character
        {
            '\\' => backslashes.push('\\'),
            '"' => push_quoted_quote(&mut quoted, &mut backslashes),
            other =>
            {
                quoted.push_str(&backslashes);
                quoted.push(other);
                backslashes.clear();
            }
        }
    }
    quoted.push_str(&backslashes);
    quoted.push_str(&backslashes);
    quoted.push('"');
    return quoted;
}

/// Append the escaped form of a quote seen while quoting a Windows argument:
/// the backslashes before it double, then the quote itself is escaped.
pub(super) fn push_quoted_quote(quoted: &mut String, backslashes: &mut String)
{
    quoted.push_str(backslashes);
    quoted.push_str(backslashes);
    quoted.push_str("\\\"");
    backslashes.clear();
}
