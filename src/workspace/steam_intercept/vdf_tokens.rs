//! Tokenizing Steam's VDF text into quoted strings, braces and bare words with their byte spans.

use super::AppError;

pub(super) fn tokenize_vdf(text: &str) -> Result<Vec<VdfToken>, AppError>
{
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len()
    {
        match bytes[index]
        {
            b' ' | b'\t' | b'\r' | b'\n' => index += 1,
            b'/' if bytes.get(index + 1) == Some(&b'/') =>
            {
                while index < bytes.len() && bytes[index] != b'\n'
                {
                    index += 1;
                }
            }
            b'{' =>
            {
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Open,
                    start: index,
                    end: index + 1,
                    value: String::new(),
                });
                index += 1;
            }
            b'}' =>
            {
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Close,
                    start: index,
                    end: index + 1,
                    value: String::new(),
                });
                index += 1;
            }
            b'"' =>
            {
                let start = index;
                let value = read_vdf_string(bytes, text, &mut index)?;
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Str,
                    start,
                    end: index,
                    value,
                });
            }
            _ =>
            {
                let start = index;
                while index < bytes.len()
                    && !matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n' | b'{' | b'}')
                {
                    index += 1;
                }
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Bare,
                    start,
                    end: index,
                    value: text[start..index].to_string(),
                });
            }
        }
    }
    return Ok(tokens);
}

/// Read one quoted VDF string, leaving `index` just past its closing quote.
pub(super) fn read_vdf_string(
    bytes: &[u8],
    text: &str,
    index: &mut usize,
) -> Result<String, AppError>
{
    *index += 1;
    let mut value = String::new();
    while *index < bytes.len()
    {
        match bytes[*index]
        {
            b'"' => break,
            b'\\' => push_escaped_char(text, index, &mut value)?,
            _ =>
            {
                let character = text[*index..]
                    .chars()
                    .next()
                    .ok_or_else(|| {
                        AppError::Usage("invalid UTF-8 in Steam config".to_string())
                    })?;
                value.push(character);
                *index += character.len_utf8();
            }
        }
    }
    if *index >= bytes.len() || bytes[*index] != b'"'
    {
        return Err(AppError::Usage(
            "unterminated string in Steam config".to_string(),
        ));
    }
    *index += 1;
    return Ok(value);
}

/// Decode one backslash escape and append it, advancing past the escaped
/// character. The character is read whole: stepping a single byte past the
/// backslash lands inside one outside ASCII, and the next read of the text
/// then panicked.
pub(super) fn push_escaped_char(text: &str, index: &mut usize, value: &mut String) -> Result<(), AppError>
{
    *index += 1;
    let escaped = text
        .get(*index..)
        .and_then(|rest| rest.chars().next())
        .ok_or_else(|| AppError::Usage("unterminated escape in Steam config".to_string()))?;
    value.push(match escaped
               {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        other => other,
               });
    *index += escaped.len_utf8();
    return Ok(());
}

/// A quoted VDF string with the value span recorded.
#[derive(Clone, Debug)]
pub(super) struct VdfToken
{
    pub(super) kind: VdfTokenKind,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VdfTokenKind
{
    Str,
    Open,
    Close,
    Bare,
}
