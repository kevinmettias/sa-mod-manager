//! Byte styling for the raw view: category colours, nesting depth, checksum
//! ranges and diff change flags.

use crate::capabilities::save_layout::annotated::{AnnotatedLayout, ByteRange};

const PALETTE: [(u8, u8, u8); 12] = [
    (102, 194, 165),
    (252, 141, 98),
    (141, 160, 203),
    (231, 138, 195),
    (166, 216, 84),
    (255, 217, 102),
    (180, 141, 214),
    (109, 213, 237),
    (247, 156, 156),
    (163, 204, 126),
    (255, 180, 130),
    (160, 190, 255),
];

const NEUTRAL: (u8, u8, u8) = (148, 148, 148);

/// Whether a byte is the checksum store or lies in its covered range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChecksumMark
{
    pub store: bool,
    pub covered: bool,
}

/// One byte's resolved style in the raw view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawByteStyle
{
    pub mapped: bool,
    pub field_index: Option<usize>,
    pub category: String,
    pub depth: usize,
    pub color: (u8, u8, u8),
    pub checksum: ChecksumMark,
    pub changed: bool,
}

/// Precomputed per-byte field, region, checksum and change ownership.
#[derive(Clone, Debug)]
pub(crate) struct ByteStyleMap
{
    field_at: Vec<Option<usize>>,
    region_at: Vec<Option<usize>>,
    field_depths: Vec<usize>,
    changed: Vec<bool>,
    checksum_store: Option<ByteRange>,
    checksum_covered: Option<ByteRange>,
}

/// How deeply nested a field path is: `player.cash` is depth 1.
pub(crate) fn path_depth(path: &str) -> usize
{
    return super::tree::path_segments(path).len().saturating_sub(1);
}

/// A stable category colour chosen from the palette by category hash.
pub(crate) fn category_color(category: &str) -> (u8, u8, u8)
{
    if category.is_empty()
    {
        return NEUTRAL;
    }
    let mut hash = 2_166_136_261u32;
    for byte in category.as_bytes()
    {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    let modulus = u32::try_from(PALETTE.len()).unwrap_or(1);
    let index = usize::try_from(hash.checked_rem(modulus).unwrap_or(0)).unwrap_or(0);
    return PALETTE.get(index).copied().unwrap_or(NEUTRAL);
}

/// Darken a category colour for each nested path level.
pub(crate) fn shade_color(color: (u8, u8, u8), depth: usize) -> (u8, u8, u8)
{
    let cut = u8::try_from(depth.saturating_mul(18).min(140)).unwrap_or(0);
    return (
        color.0.saturating_sub(cut),
        color.1.saturating_sub(cut),
        color.2.saturating_sub(cut),
    );
}

/// Format a colour as a CSS `rgb(...)` value.
pub(crate) fn css_color(color: (u8, u8, u8)) -> String
{
    return format!("rgb({} {} {})", color.0, color.1, color.2);
}

pub(super) fn range_contains(range: &ByteRange, offset: usize) -> bool
{
    return offset >= range.from && offset < range.to;
}

impl ByteStyleMap
{
    pub(super) fn new(bytes_len: usize, annotated: &AnnotatedLayout, changed: Vec<bool>) -> Self
    {
        let mut field_at = vec![None; bytes_len];
        let mut field_depths = Vec::with_capacity(annotated.fields.len());
        for (index, field) in annotated.fields.iter().enumerate()
        {
            let depth = path_depth(&field.path);
            field_depths.push(depth);
            let end = field.offset.saturating_add(field.length).min(bytes_len);
            if field.offset >= end
            {
                continue;
            }
            for slot in field_at
                .iter_mut()
                .skip(field.offset)
                .take(end.saturating_sub(field.offset))
            {
                let replace = match *slot
                {
                    Some(existing) => field_depths.get(existing).copied().unwrap_or(0) < depth,
                    None => true,
                };
                if replace
                {
                    *slot = Some(index);
                }
            }
        }
        let mut region_at = vec![None; bytes_len];
        for (index, region) in annotated.regions.iter().enumerate()
        {
            let end = region.to.min(bytes_len);
            if region.from >= end
            {
                continue;
            }
            for slot in region_at
                .iter_mut()
                .skip(region.from)
                .take(end.saturating_sub(region.from))
            {
                if slot.is_none()
                {
                    *slot = Some(index);
                }
            }
        }
        let (checksum_store, checksum_covered) = match &annotated.checksum
        {
            Some(checksum) => (Some(checksum.store), Some(checksum.covers)),
            None => (None, None),
        };
        return Self {
            field_at,
            region_at,
            field_depths,
            changed,
            checksum_store,
            checksum_covered,
        };
    }

    pub(super) fn style_at(&self, offset: usize, annotated: &AnnotatedLayout) -> RawByteStyle
    {
        let changed = self.changed.get(offset).copied().unwrap_or(false);
        let checksum = ChecksumMark {
            store: self
                .checksum_store
                .as_ref()
                .is_some_and(|range| range_contains(range, offset)),
            covered: self
                .checksum_covered
                .as_ref()
                .is_some_and(|range| range_contains(range, offset)),
        };
        let field_index = self.field_at.get(offset).copied().flatten();
        if let Some(index) = field_index
        {
            let Some(field) = annotated.fields.get(index) else
            {
                return neutral_style(changed);
            };
            let depth = self.field_depths.get(index).copied().unwrap_or(0);
            let color = shade_color(category_color(&field.category), depth);
            return RawByteStyle {
                mapped: true,
                field_index: Some(index),
                category: field.category.clone(),
                depth,
                color,
                checksum,
                changed,
            };
        }
        let region_index = self.region_at.get(offset).copied().flatten();
        if let Some(index) = region_index
        {
            let Some(region) = annotated.regions.get(index) else
            {
                return neutral_style(changed);
            };
            return RawByteStyle {
                mapped: true,
                field_index: None,
                category: region.category.clone(),
                depth: 0,
                color: category_color(&region.category),
                checksum,
                changed,
            };
        }
        let mut style = neutral_style(changed);
        style.checksum = checksum;
        return style;
    }
}

fn neutral_style(changed: bool) -> RawByteStyle
{
    return RawByteStyle {
        mapped: false,
        field_index: None,
        category: "unmapped".to_string(),
        depth: 0,
        color: NEUTRAL,
        checksum: ChecksumMark::default(),
        changed,
    };
}
