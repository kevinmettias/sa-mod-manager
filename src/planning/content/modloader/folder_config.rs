//! Reading and editing the [Folder.Config] section: the active profile and the priority limit.

use super::{ini_value_in_section, IniLookup, MODLOADER_PRIORITY_PAIR_DIVISOR_I32};

/// ModLoader's default upper bound for folder priorities (`PriorityLimit`).
pub(in crate::planning::content) const MODLOADER_DEFAULT_PRIORITY_LIMIT: i32 = 100;

/// The active ModLoader profile named in `[Folder.Config] Profile = …`,
/// defaulting to `Default` (ModLoader's own default) when unset. This is the
/// profile whose `Priority` section actually governs load order, so the manager
/// writes into it rather than assuming `Default`.
pub(crate) fn modloader_active_profile(ini: &str) -> String
{
    return ini_value_in_section(IniLookup { ini, section: "folder.config", key: "profile" }).unwrap_or_else(|| "Default".to_string());
}

/// The `PriorityLimit` from `[Folder.Config]`, defaulting to 100 and floored at
/// 2 so a spread of distinct priorities is always possible.
pub(crate) fn modloader_priority_limit(ini: &str) -> i32
{
    return ini_value_in_section(IniLookup { ini, section: "folder.config", key: "prioritylimit" })
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(MODLOADER_DEFAULT_PRIORITY_LIMIT)
        .max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32);
}

/// Point `[Folder.Config] Profile` at `profile`, leaving every other line
/// untouched. Used only by an explicit `--activate`; the default renderer keeps
/// the user's active profile and relies on `-modprof`.
pub(crate) fn set_folder_config_profile(text: &str, profile: &str) -> String
{
    return set_folder_config_value(FolderConfigEdit { text, key: "Profile", value: profile });
}

/// Set `key = value` in the first `[Folder.Config]` section, leaving every
/// other line untouched: a line already there is replaced, a missing one is
/// added to that section, and a file without the section gains one.
pub(in crate::planning::content) struct FolderConfigEdit<'a>
{
    pub(in crate::planning::content) text: &'a str,
    pub(in crate::planning::content) key: &'a str,
    pub(in crate::planning::content) value: &'a str,
}

pub(in crate::planning::content) fn set_folder_config_value(edit: FolderConfigEdit<'_>) -> String
{
    let text = edit.text;
    let line_text = format!("{} = {}", edit.key, edit.value);
    let mut out: Vec<String> = Vec::new();
    let mut in_folder_config = false;
    let mut replaced = false;
    // Where a missing line goes: after the last line of the first
    // `[Folder.Config]` section that is not blank (or after its header).
    let mut insert_at: Option<usize> = None;
    let mut seen_folder_config = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            in_folder_config = trimmed.eq_ignore_ascii_case("[Folder.Config]") && !seen_folder_config;
            if in_folder_config
            {
                seen_folder_config = true;
                insert_at = Some(out.len().saturating_add(1));
            }
        }
        else if in_folder_config && !trimmed.is_empty()
        {
            insert_at = Some(out.len().saturating_add(1));
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if in_folder_config && !replaced && key.eq_ignore_ascii_case(edit.key)
        {
            out.push(line_text.clone());
            replaced = true;
            continue;
        }
        out.push(line.to_string());
    }
    // A `[Folder.Config]` section without the key takes it in place:
    // a second section of that name left ModLoader two to choose between.
    if !replaced
        && let Some(index) = insert_at
    {
        out.insert(index, line_text.clone());
        replaced = true;
    }
    let mut result = out.join("\n");
    if !replaced
    {
        result.push_str("\n\n[Folder.Config]\n");
        result.push_str(&line_text);
    }
    result.push('\n');
    return result;
}
