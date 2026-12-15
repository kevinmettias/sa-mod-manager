//! Parsing a mature tool's ordered list (MO2 `modlist.txt`, Bethesda `plugins.txt`, a plain list) into entries.

use super::ExternalOrderFormat;

/// One entry from a mature tool's ordered list.
pub(crate) struct ImportListEntry
{
    pub(crate) name: String,
    /// `None` when the format carries no activation marker on this line;
    /// `Some` carries the marker (MO2 `+`/`-`, Bethesda `*`).
    pub(crate) enabled: Option<bool>,
    /// True for an MO2 separator row (`Graphics_separator`): an organizer
    /// divider, not a mod name.
    pub(crate) separator: bool,
}

/// Entries from a mature tool's ordered list. MO2 `modlist.txt` follows MO2's
/// own parser: `-` is disabled, `+` and `*` are enabled (the star marks a mod
/// MO2 treats as foreign), an unprefixed line is an enabled mod name, and a
/// name ending in `_separator` is a group divider. Its first line is a `#`
/// comment; a community-shared copy may carry a UTF-8 BOM, which is stripped
/// here because it would otherwise defeat both the comment and marker checks.
/// MO2 writes top = highest priority, so callers reverse the list. A plain
/// list is load order first-to-last.
pub(crate) fn parse_import_entries(
    text: &str,
    format: ExternalOrderFormat,
) -> Vec<ImportListEntry>
{
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut entries = Vec::new();
    for raw in text.lines()
    {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#')
        {
            continue;
        }
        let (name, enabled) = match format
        {
            ExternalOrderFormat::Mo2 => {
                let mut chars = line.chars();
                match chars.next()
                {
                    Some('+') => (chars.as_str().trim(), Some(true)),
                    Some('-') => (chars.as_str().trim(), Some(false)),
                    Some('*') => (chars.as_str().trim(), Some(true)),
                    _ => (line, Some(true)),
                }
            }
            ExternalOrderFormat::Bethesda => {
                // `plugins.txt` marks enabled plugins with `*`; an unprefixed
                // plugin is installed but disabled, not merely unmarked.
                match line.strip_prefix('*')
                {
                    Some(rest) => (rest.trim(), Some(true)),
                    None => (line, Some(false)),
                }
            }
            ExternalOrderFormat::Plain => (line, None),
        };
        let name = name.trim().trim_matches('"').trim();
        if name.is_empty()
        {
            continue;
        }
        let mut separator = false;
        let mut name = name.to_string();
        // Lowercasing ASCII keeps every byte offset, so the stem's length is
        // where the suffix starts in `name` as well.
        let separator_stem = name
            .to_ascii_lowercase()
            .strip_suffix("_separator")
            .map(str::len);
        if format == ExternalOrderFormat::Mo2
            && let Some(stem_len) = separator_stem
        {
            separator = true;
            name.truncate(stem_len);
            name = name.trim().to_string();
        }
        entries.push(ImportListEntry {
            name,
            enabled,
            separator,
        });
    }
    return entries;
}
