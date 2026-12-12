
fn apply_set_key_patches(
    lines: &mut Vec<String>,
    patches: &[LinePatch],
    default_separator: &str,
) -> SetKeyPatchResult
{
    let mut by_key: BTreeMap<(Option<String>, String), Vec<usize>> = BTreeMap::new();
    let mut current_section: Option<String> = None;
    let mut sections_present: BTreeSet<String> = BTreeSet::new();
    for (index, line) in lines.iter().enumerate()
    {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            sections_present.insert(section.to_ascii_lowercase());
            continue;
        }
        let Some(parts) = parse_key_line(line) else {
            continue;
        };
        by_key
            .entry((
                current_section
                    .as_ref()
                    .map(|section| section.to_ascii_lowercase()),
                parts.key.to_ascii_lowercase(),
            ))
            .or_default()
            .push(index);
    }
    let mut applied = 0usize;
    // Keys queued for insertion, in patch order: (section, key, value, the
    // section the line lands in). Like the sequential path, a later patch sees
    // what an earlier one inserted, so `K=1 [A]` then `K=2 [A]` yields one
    // `K=2`, not a stale first `K=1`. A section-less insert is appended at the
    // end of the file, so it lands in whichever section is last there by
    // then: the file's own last section, or one an earlier insert creates.
    let mut trailing_section: Option<String> = current_section.clone();
    let mut inserts: Vec<PendingInsert<'_>> = Vec::new();
    for patch in patches
    {
        let key = patch.key.as_deref().unwrap_or_default();
        let value = patch.value.as_deref().unwrap_or_default();
        let mut matched_insert = false;
        for insert in inserts.iter_mut()
        {
            if insert.key.eq_ignore_ascii_case(key)
                && is_section_match(patch.section.as_deref(), insert.created_section.as_deref())
            {
                insert.value = value;
                matched_insert = true;
            }
        }
        let indices: Vec<usize> = match patch.section.as_deref()
        {
            Some(section) =>
            {
                by_key
                    .get(&(
                        Some(section.to_ascii_lowercase()),
                        key.to_ascii_lowercase(),
                    ))
                    .cloned()
                    .unwrap_or_default()
            }
            None => by_key
                .iter()
                .filter(|((_, candidate), _)| candidate.eq_ignore_ascii_case(key))
                .flat_map(|(_, indices)| indices.iter().copied())
                .collect(),
        };
        if indices.is_empty() && !matched_insert
        {
            let lands_in = pending_insert_section(
                patch.section.as_deref(),
                &mut sections_present,
                &mut trailing_section,
            );
            inserts.push(PendingInsert {
                section: patch.section.as_deref(),
                key,
                value,
                created_section: lands_in,
            });
            applied += 1;
            continue;
        }
        for index in indices
        {
            let Some(parts) = parse_key_line(&lines[index]) else {
                continue;
            };
            lines[index] = format!(
                "{}{}{}{}",
                parts.prefix, parts.key, parts.separator, value
            );
        }
        applied += 1;
    }
    for PendingInsert { section, key, value, .. } in inserts
    {
        insert_key_line(
            lines,
            InsertedKey {
                key,
                value,
                section,
                separator: default_separator,
            },
        );
    }
    return SetKeyPatchResult { applied, unmatched: Vec::new() };
}

/// Where a not-yet-written insert lands, creating a missing section at the end.
fn pending_insert_section(
    section: Option<&str>,
    sections_present: &mut BTreeSet<String>,
    trailing_section: &mut Option<String>,
) -> Option<String>
{
    let Some(section) = section else {
        return trailing_section.clone();
    };
    if sections_present.insert(section.to_ascii_lowercase())
    {
        *trailing_section = Some(section.to_string());
    }
    return Some(section.to_string());
}

/// Replace every matching key line (within the requested section) or append the
/// key when none matched. Returns whether the file was changed.
/// Apply a whole run of `set-key` patches with one index of the key lines.
struct SetKeyPatchResult
{
    applied: usize,
    unmatched: Vec<String>,
}

/// Semantics match [`try_apply_set_key`]: every matching line in scope is replaced,
/// and a key with no match is inserted by the normal placement rules.
/// A key this pass has inserted but not yet written to the text.
struct PendingInsert<'a>
{
    section: Option<&'a str>,
    key: &'a str,
    value: &'a str,
    created_section: Option<String>,
}

fn try_apply_set_key(lines: &mut Vec<String>, patch: &LinePatch, default_separator: &str) -> bool
{
    let key = patch.key.as_deref().unwrap_or_default();
    let value = patch.value.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let mut replaced = false;
    for line in lines.iter_mut()
    {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            continue;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            continue;
        }
        let Some(parts) = parse_key_line(line) else {
            continue;
        };
        if !parts.key.eq_ignore_ascii_case(key)
        {
            continue;
        }
        let replacement = format!("{}{}{}{}", parts.prefix, parts.key, parts.separator, value);
        *line = replacement;
        replaced = true;
    }
    if !replaced
    {
        insert_key_line(
            lines,
            InsertedKey {
                key,
                value,
                section: wanted_section,
                separator: default_separator,
            },
        );
    }
    return true;
}

fn remove_key_lines(lines: &mut Vec<String>, patch: &LinePatch) -> usize
{
    let key = patch.key.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let before = lines.len();
    lines.retain(|line| {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            return true;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            return true;
        }
        let Some(parts) = parse_key_line(line) else {
            return true;
        };
        return !parts.key.eq_ignore_ascii_case(key);
    });
    return before - lines.len();
}

/// Split a key/value line into its parts, accepting `key=value`,
/// `key: value` (colon only before the first whitespace) and
/// whitespace-separated token tables. Comments and section headers are skipped.
fn parse_key_line(line: &str) -> Option<KeyLineParts<'_>>
{
    let trimmed = line.trim_start();
    let is_special = trimmed.is_empty()
        || trimmed.starts_with('[')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
        || trimmed.starts_with("//");
    if is_special
    {
        return None;
    }
    let prefix = &line[..line.len() - trimmed.len()];
    if let Some(index) = trimmed.find('=')
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    // A ':' is only a key separator before the first whitespace; a later one is
    // part of the value (a URL or a Windows path).
    let colon = trimmed
        .find(':')
        .filter(|index| !trimmed[..*index].contains(char::is_whitespace));
    if let Some(index) = colon
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    let token_end = trimmed.find(char::is_whitespace)?;
    let key = &trimmed[..token_end];
    let rest = &trimmed[token_end..];
    let separator_len = rest.len() - rest.trim_start().len();
    return Some(KeyLineParts {
        prefix,
        key,
        separator: &rest[..separator_len],
        value: &rest[separator_len..],
    });
}

/// One key line to append when no existing line matched.
struct InsertedKey<'a>
{
    key: &'a str,
    value: &'a str,
    section: Option<&'a str>,
    separator: &'a str,
}

fn split_key_parts<'a>(
    prefix: &'a str,
    trimmed: &'a str,
    index: usize,
    separator_len: usize,
) -> Option<KeyLineParts<'a>>
{
    let key = trimmed[..index].trim_end();
    if key.is_empty()
    {
        return None;
    }
    let value_start = index + separator_len;
    let value = trimmed[value_start..].trim_start();
    let separator_end = value_start + (trimmed[value_start..].len() - value.len());
    return Some(KeyLineParts {
        prefix,
        key,
        separator: &trimmed[key.len()..separator_end],
        value,
    });
}

fn insert_key_line(lines: &mut Vec<String>, inserted: InsertedKey<'_>)
{
    let new_line = format!("{}{}{}", inserted.key, inserted.separator, inserted.value);
    let Some(section) = inserted.section else {
        lines.push(new_line);
        return;
    };
    let mut header_index: Option<usize> = None;
    let mut insert_at = lines.len();
    for (index, line) in lines.iter().enumerate()
    {
        let Some(name) = section_header_name(line) else {
            continue;
        };
        if header_index.is_some()
        {
            insert_at = index;
            break;
        }
        if name.eq_ignore_ascii_case(section)
        {
            header_index = Some(index);
        }
    }
    if header_index.is_some()
    {
        lines.insert(insert_at, new_line);
        return;
    }
    // The section does not exist yet: add it at the end so the key has a home.
    if !lines.is_empty()
    {
        lines.push(String::new());
    }
    lines.push(format!("[{section}]"));
    lines.push(new_line);
}
