//! Applying a whole run of set-key patches against one index of the key lines.

use super::{LinePatch, PatchOperation, BTreeMap, BTreeSet, section_header_name, parse_key_line, is_section_match, insert_key_line, InsertedKey};

/// Apply line operations in order. A `replace-line`/`remove-line`/`insert-after`
/// applies to every matching line; an unmatched match is reported instead of
/// failing the run, so a patch survives a mod update that moved a line.
/// Whether every patch is a `set-key`, the shape a preset mix always produces.
pub(super) fn has_all_set_key_patches(patches: &[LinePatch]) -> bool
{
    if patches.is_empty()
    {
        return false;
    }
    return patches
        .iter()
        .all(|patch| patch.operation == PatchOperation::SetKey);
}

pub(super) fn apply_set_key_patches(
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
            applied = applied.saturating_add(1);
            continue;
        }
        for index in indices
        {
            let Some(line) = lines.get_mut(index) else {
                continue;
            };
            let Some(parts) = parse_key_line(line) else {
                continue;
            };
            let replaced = format!(
                "{}{}{}{}",
                parts.prefix, parts.key, parts.separator, value
            );
            *line = replaced;
        }
        applied = applied.saturating_add(1);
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
pub(super) fn pending_insert_section(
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
pub(super) struct SetKeyPatchResult
{
    pub(super) applied: usize,
    pub(super) unmatched: Vec<String>,
}

/// Semantics match [`try_apply_set_key`]: every matching line in scope is replaced,
/// and a key with no match is inserted by the normal placement rules.
/// A key this pass has inserted but not yet written to the text.
pub(super) struct PendingInsert<'a>
{
    pub(super) section: Option<&'a str>,
    pub(super) key: &'a str,
    pub(super) value: &'a str,
    pub(super) created_section: Option<String>,
}
