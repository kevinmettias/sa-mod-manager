// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// ASCII control characters end just below space.
const CONTROL_MAX: u32 = 0x20;

pub(crate) fn escape_value(value: &str) -> String
{
    return value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('|', "\\|");
}

pub(crate) fn json_escape(value: &str) -> String
{
    let mut out = String::new();
    for ch in value.chars()
    {
        match ch
        {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // JSON forbids every other control character raw in a string.
            control if u32::from(control) < CONTROL_MAX => {
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => out.push(other),
        }
    }
    return out;
}

pub(crate) fn unescape_value(value: &str) -> String
{
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next()
    {
        if ch != '\\'
        {
            out.push(ch);
            continue;
        }
        match chars.next()
        {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('|') => out.push('|'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    return out;
}

pub(crate) fn unix_now() -> u64
{
    return SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

#[cfg(test)]
mod tests
{
    use super::*;


    #[test]
    fn json_escape_produces_a_string_json_reads_back()
    {
        // Text from readmes reaches generated JSON through this function. A
        // DOS end-of-file mark (\x1a) or another control character passed
        // through raw, which JSON forbids: the mod.json was invalid and the
        // import failed on every retry.
        for text in json_escape_produces_a_string_json_reads_back_cases()
        {
            let parsed: String = serde_json::from_str(&format!("\"{}\"", json_escape(text)))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|err| panic!("{text:?} escaped to invalid JSON: {err}"));
            assert_eq!(parsed, text);
        }
    }

    /// Cases for `json_escape_produces_a_string_json_reads_back`, declared apart from the logic that reads them.
    fn json_escape_produces_a_string_json_reads_back_cases() -> Vec<&'static str>
    {
        return vec!["copy the CLEO folder.\u{1a}", "nul\u{0}here", "bell\u{7}", "tab\tquote\"slash\\"];
    }
}
