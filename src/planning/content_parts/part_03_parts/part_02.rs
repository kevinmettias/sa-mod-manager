/// Raise `[Folder.Config] PriorityLimit` to `limit` when the ini allows less.
/// ModLoader reads the limit only there and clamps every priority to it, so a
/// profile spreading more folders than the limit allows collapsed neighbours
/// into ties, which ModLoader breaks by folder name instead of load order. A
/// higher limit the user set is kept.
fn raise_priority_limit(text: &str, limit: i32) -> RenderedProfileSection
{
    if modloader_priority_limit(text) >= limit
    {
        return RenderedProfileSection { text: text.to_string(), changed: false };
    }
    let value = limit.to_string();
    let raised = set_folder_config_value(FolderConfigEdit { text, key: "PriorityLimit", value: &value });
    return RenderedProfileSection { text: raised, changed: true };
}

/// Set `key = value` in the first `[Folder.Config]` section, leaving every
/// other line untouched: a line already there is replaced, a missing one is
/// added to that section, and a file without the section gains one.
struct FolderConfigEdit<'a>
{
    text: &'a str,
    key: &'a str,
    value: &'a str,
}

fn set_folder_config_value(edit: FolderConfigEdit<'_>) -> String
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
                insert_at = Some(out.len() + 1);
            }
        }
        else if in_folder_config && !trimmed.is_empty()
        {
            insert_at = Some(out.len() + 1);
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

/// Point an existing managed `[Profiles.<name>.Config]` section's `Parents`
/// at `parent`, adding the line when it is missing. A stale parent kept adding
/// its IgnoreMods and priorities to every later run of the profile.
fn set_profile_config_parent(edit: ProfileConfigSectionEdit<'_>) -> RenderedProfileSection
{
    let header = format!("[Profiles.{}.Config]", edit.profile);
    let wanted = format!("Parents = {}", edit.parent);
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut found = false;
    let mut changed = false;
    let mut header_at: Option<usize> = None;
    for line in edit.text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            in_section = trimmed.eq_ignore_ascii_case(&header);
            out.push(line.to_string());
            if in_section && header_at.is_none()
            {
                header_at = Some(out.len());
            }
            continue;
        }
        let (key, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
        let is_parents_line = key.trim().eq_ignore_ascii_case("parents");
        if in_section && is_parents_line
        {
            found = true;
            if !value.trim().eq_ignore_ascii_case(edit.parent)
            {
                out.push(wanted.clone());
                changed = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if !found
        && let Some(index) = header_at
    {
        out.insert(index, wanted);
        changed = true;
    }
    let mut text = out.join("\n");
    if edit.text.ends_with('\n')
    {
        text.push('\n');
    }
    return RenderedProfileSection { text, changed };
}

fn set_profile_list_section(edit: ProfileListSectionEdit<'_>) -> RenderedProfileSection
{
    let text = edit.text;
    let profile = edit.profile;
    let section = edit.section;
    let entries = edit.entries;
    let header = format!("[Profiles.{profile}.{section}]");
    // Drop any existing managed block (header + its body up to the next section),
    // preserving everything else.
    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        let is_header = trimmed.starts_with('[') && trimmed.ends_with(']');
        if skipping
        {
            if is_header
            {
                skipping = false;
            }
            else
            {
                continue;
            }
        }
        if is_header && trimmed.eq_ignore_ascii_case(&header)
        {
            skipping = true;
            continue;
        }
        out.push(line.to_string());
    }
    if !entries.is_empty()
    {
        if out.last().map(|line| !line.trim().is_empty()).unwrap_or(false)
        {
            out.push(String::new());
        }
        out.push(header);
        for entry in entries
        {
            out.push(entry.clone());
        }
    }
    let mut result = out.join("\n");
    if !result.is_empty() && !result.ends_with('\n')
    {
        result.push('\n');
    }
    let changed = result.trim_end() != text.trim_end();
    return RenderedProfileSection { text: result, changed };
}

/// Ensure a `[Profiles.<profile>.Config]` section exists (creating it with
/// `Parents = parent` when absent, so ModLoader recognizes the profile). Returns
/// the text and whether it was changed.
struct ProfileConfigSectionEdit<'a>
{
    text: &'a str,
    profile: &'a str,
    parent: &'a str,
}

fn ini_value_in_section(lookup: IniLookup<'_>) -> Option<String>
{
    let ini = lookup.ini;
    let section = lookup.section;
    let key = lookup.key;
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(header) = line.strip_prefix('[').and_then(|section_text| section_text.strip_suffix(']'))
        {
            in_section = header.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section
        {
            continue;
        }
        if let Some((found, value)) = line.split_once('=')
            && found.trim().eq_ignore_ascii_case(key)
        {
            return Some(value.trim().to_string());
        }
    }
    return None;
}
