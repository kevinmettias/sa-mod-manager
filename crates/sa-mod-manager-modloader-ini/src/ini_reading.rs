//! Reading modloader.ini: the file from the game folder in whatever encoding it was written, its bracketed sections with their key = value lines, and single-key lookups.

/// One `[name]` section of an ini with its `key = value` lines, inline `;`
/// comments stripped.
pub struct IniSection
{
    pub name: String,
    pub entries: Vec<(String, String)>,
}

pub fn ini_sections(text: &str) -> Vec<IniSection>
{
    let mut sections: Vec<IniSection> = vec![IniSection {
        name: String::new(),
        entries: Vec::new(),
    }];
    for raw in text.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|text| text.strip_suffix(']'))
        {
            sections.push(IniSection {
                name: name.trim().to_string(),
                entries: Vec::new(),
            });
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && let Some(section) = sections.last_mut()
        {
            section
                .entries
                .push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    return sections;
}

/// First `key = value` in the section whose header equals `section`
/// (case-insensitive), with inline `;` comments stripped.
pub struct IniLookup<'a>
{
    pub ini: &'a str,
    pub section: &'a str,
    pub key: &'a str,
}

pub fn ini_value_in_section(lookup: IniLookup<'_>) -> Option<String>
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

/// `rendered`, whose lines end in a line feed, with the line ends of
/// `original`: a file from a Windows editor stays one, and only the lines that
/// changed differ in it.
pub(crate) fn with_line_ends_of(original: &str, rendered: String) -> String
{
    if !original.contains("\r\n")
    {
        return rendered;
    }
    return rendered.replace("\r\n", "\n").replace('\n', "\r\n");
}
