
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
