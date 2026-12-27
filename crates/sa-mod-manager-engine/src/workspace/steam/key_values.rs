//! Tokenizing lines of Valve's `KeyValues` text format.

/// A VDF key/value pair is two tokens.
pub(super) const KEY_VALUE_TOKENS: usize = 2;

/// The first two quoted strings on a line, with Valve's backslash escapes.
pub(super) fn quoted_tokens(line: &str) -> Vec<String>
{
    let mut tokens = Vec::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next()
    {
        if ch != '"'
        {
            continue;
        }
        let mut token = String::new();
        let mut escaped = false;
        for ch in chars.by_ref()
        {
            if escaped
            {
                token.push(ch);
                escaped = false;
            }
            else if ch == '\\'
            {
                escaped = true;
            }
            else if ch == '"'
            {
                break;
            }
            else
            {
                token.push(ch);
            }
        }
        tokens.push(token);
        if tokens.len() == KEY_VALUE_TOKENS
        {
            break;
        }
    }
    return tokens;
}
