//! Raw-view diff model: changed bytes, changed fields and changed unmapped
//! ranges between two saves.

use crate::capabilities::save_layout::annotated::{AnnotatedLayout, ByteRange};

/// One field whose bytes changed in a diff.
#[derive(Clone, Debug)]
pub(crate) struct RawDiffField
{
    pub path: String,
    pub offset: usize,
    pub length: usize,
    pub category: String,
    pub left: Option<serde_json::Value>,
    pub right: Option<serde_json::Value>,
}

/// The diff summary shown beside the raw bytes.
#[derive(Clone, Debug)]
pub(crate) struct RawDiff
{
    pub left_len: usize,
    pub right_len: usize,
    pub changed_ranges: Vec<ByteRange>,
    pub changed_fields: Vec<RawDiffField>,
    pub changed_unmapped_ranges: Vec<ByteRange>,
}

/// Compute the raw diff between two save buffers and their layouts.
pub(crate) fn compute_diff(
    left_bytes: &[u8],
    left: &AnnotatedLayout,
    right_bytes: &[u8],
    right: &AnnotatedLayout,
) -> RawDiff
{
    let max_len = left_bytes.len().max(right_bytes.len());
    let mut changed_ranges: Vec<ByteRange> = Vec::new();
    for offset in 0..max_len
    {
        let differs = left_bytes.get(offset) != right_bytes.get(offset);
        if differs
        {
            push_changed_offset(&mut changed_ranges, offset);
        }
    }
    let mut changed_fields = Vec::new();
    let mut seen_paths = std::collections::BTreeSet::new();
    let right_by_path: std::collections::BTreeMap<&str, &crate::capabilities::save_layout::annotated::AnnotatedField> =
        right.fields.iter().map(|field| (field.path.as_str(), field)).collect();
    for field in &left.fields
    {
        if range_changed(field.offset, field.length, &changed_ranges)
        {
            seen_paths.insert(field.path.clone());
            let other = right_by_path.get(field.path.as_str());
            // Another bit of the same byte changed, not this one.
            if field.bits.is_some() && other.is_some_and(|other| return other.value == field.value)
            {
                continue;
            }
            changed_fields.push(RawDiffField {
                path: field.path.clone(),
                offset: field.offset,
                length: field.length,
                category: field.category.clone(),
                left: Some(field.value.clone()),
                right: other.map(|other| return other.value.clone()),
            });
        }
    }
    for field in &right.fields
    {
        if seen_paths.contains(&field.path)
        {
            continue;
        }
        if range_changed(field.offset, field.length, &changed_ranges)
        {
            changed_fields.push(RawDiffField {
                path: field.path.clone(),
                offset: field.offset,
                length: field.length,
                category: field.category.clone(),
                left: None,
                right: Some(field.value.clone()),
            });
        }
    }
    let changed_unmapped_ranges = changed_unmapped(left, &changed_ranges);
    return RawDiff {
        left_len: left_bytes.len(),
        right_len: right_bytes.len(),
        changed_ranges,
        changed_fields,
        changed_unmapped_ranges,
    };
}

fn push_changed_offset(ranges: &mut Vec<ByteRange>, offset: usize)
{
    let next = offset.saturating_add(1);
    if let Some(last) = ranges.last_mut()
    {
        if last.to == offset
        {
            last.to = next;
            return;
        }
    }
    ranges.push(ByteRange { from: offset, to: next });
}

fn range_changed(offset: usize, length: usize, ranges: &[ByteRange]) -> bool
{
    let end = offset.saturating_add(length);
    return ranges
        .iter()
        .any(|range| range.from < end && offset < range.to);
}

fn changed_unmapped(annotated: &AnnotatedLayout, changed: &[ByteRange]) -> Vec<ByteRange>
{
    let mut intersections = Vec::new();
    for unmapped in &annotated.unmapped_ranges
    {
        for range in changed
        {
            let from = unmapped.from.max(range.from);
            let to = unmapped.to.min(range.to);
            if from < to
            {
                intersections.push(ByteRange { from, to });
            }
        }
    }
    intersections.sort_by(|left, right| left.from.cmp(&right.from).then(left.to.cmp(&right.to)));
    let mut merged: Vec<ByteRange> = Vec::new();
    for range in intersections
    {
        if let Some(last) = merged.last_mut()
        {
            if range.from <= last.to
            {
                last.to = last.to.max(range.to);
                continue;
            }
        }
        merged.push(range);
    }
    return merged;
}

/// Mark which bytes of the left save are changed relative to the right.
pub(crate) fn changed_flags(left_bytes: &[u8], right_bytes: &[u8]) -> Vec<bool>
{
    return (0..left_bytes.len())
        .map(|offset| left_bytes.get(offset) != right_bytes.get(offset))
        .collect();
}
