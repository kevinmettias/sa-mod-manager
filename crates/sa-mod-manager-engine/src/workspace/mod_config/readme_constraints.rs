//! Readme load-order and conflict instructions as structured mod.json entries.

use super::{ReadmeInstruction, ReadmeOrderEntry, BTreeSet, ReadmeAction, ReadmeConflictEntry};

/// Duplicate-detection ignores text shorter than this.
pub(super) const MIN_DEDUP_TEXT_CHARS: usize = 4;

/// Readme `load after`/`load before` instructions become structured constraint
/// data, so the generic solver can use the author's own ordering statement
/// (with its line as evidence) instead of a hard-coded rule.
pub(crate) fn readme_order_entries(instructions: &[ReadmeInstruction]) -> Vec<ReadmeOrderEntry>
{
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut entries = Vec::new();
    for instruction in instructions
    {
        let kind = match instruction.action
        {
            ReadmeAction::LoadAfter => crate::model::ReadmeOrderKind::After,
            ReadmeAction::LoadBefore => crate::model::ReadmeOrderKind::Before,
            _ => continue,
        };
        let Some(target) = instruction
            .target
            .as_deref()
            .map(str::trim)
            .filter(|target| !target.is_empty())
        else {
            continue;
        };
        if !seen.insert(format!("{kind}:{}", target.to_ascii_lowercase()))
        {
            continue;
        }
        entries.push(ReadmeOrderEntry {
            kind,
            target: target.to_string(),
            evidence: format!(
                "{} line {}: {}",
                instruction.source_readme, instruction.line_number, instruction.text
            ),
        });
    }
    return entries;
}

/// Readme lines that declare another mod incompatible become structured data,
/// so preflight can warn when the named mod is enabled next to this one.
pub(crate) fn readme_conflict_entries(instructions: &[ReadmeInstruction]) -> Vec<ReadmeConflictEntry>
{
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut entries = Vec::new();
    for instruction in instructions
    {
        if instruction.action != ReadmeAction::Conflict
        {
            continue;
        }
        let text = instruction.text.trim();
        if text.len() < MIN_DEDUP_TEXT_CHARS || !seen.insert(text.to_ascii_lowercase())
        {
            continue;
        }
        entries.push(ReadmeConflictEntry {
            text: text.to_string(),
            evidence: format!(
                "{} line {}",
                instruction.source_readme, instruction.line_number
            ),
        });
    }
    return entries;
}
