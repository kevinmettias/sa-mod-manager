//! Anchor and location resolution shared by the layout interpreter and
//! checksum verification.

use crate::prelude::*;
use super::annotated::ResolvedAnchor;
use super::schema::{AnchorPosition, FormatSchema, LocationSchema};

/// One located marker occurrence table for a format.
pub(super) struct ResolvedAnchors
{
    positions: BTreeMap<String, Vec<usize>>,
    pub(super) listed: Vec<ResolvedAnchor>,
}

/// The immutable context one format's fields resolve against.
pub(super) struct LayoutContext<'a>
{
    pub(super) format: &'a FormatSchema,
    pub(super) bytes: &'a [u8],
    pub(super) logical_len: usize,
    pub(super) anchors: ResolvedAnchors,
}

impl<'a> LayoutContext<'a>
{
    pub(super) fn new(format: &'a FormatSchema, bytes: &'a [u8]) -> Result<Self, AppError>
    {
        let logical_len = format.struct_size.unwrap_or(bytes.len());
        let anchors = resolve_anchors(format, bytes)?;
        return Ok(Self {
            format,
            bytes,
            logical_len,
            anchors,
        });
    }

    pub(super) fn resolve(&self, location: &LocationSchema, context: &str) -> Result<usize, AppError>
    {
        return match location
        {
            LocationSchema::Absolute(offset) => Ok(*offset),
            LocationSchema::FromEnd { from_end } =>
            {
                self.logical_len.checked_sub(*from_end).ok_or_else(|| {
                    format_error(
                        &self.format.id,
                        &format!("{context}: from_end {from_end} exceeds the {:#x}-byte struct", self.logical_len),
                    )
                })
            }
            LocationSchema::Anchored { anchor, index, plus } =>
            {
                let Some(bases) = self.anchors.positions.get(anchor) else
                {
                    return Err(format_error(
                        &self.format.id,
                        &format!("{context}: unknown anchor `{anchor}`"),
                    ));
                };
                let Some(base) = bases.get(*index).copied() else
                {
                    return Err(format_error(
                        &self.format.id,
                        &format!(
                            "{context}: anchor `{anchor}` has {} occurrence(s), no index {index}",
                            bases.len()
                        ),
                    ));
                };
                return apply_plus(&self.format.id, context, base, *plus);
            }
        };
    }

    pub(super) fn padded_byte(&self, index: usize) -> u8
    {
        return self.bytes.get(index).copied().unwrap_or(0);
    }
}

pub(super) fn format_error(format_id: &str, message: &str) -> AppError
{
    return AppError::Usage(format!("format `{format_id}`: {message}"));
}

fn apply_plus(format_id: &str, context: &str, base: usize, plus: i64) -> Result<usize, AppError>
{
    if plus >= 0
    {
        let offset = usize::try_from(plus)
            .map_err(|_| format_error(format_id, &format!("{context}: `plus` is too large")))?;
        return base.checked_add(offset).ok_or_else(|| {
            format_error(format_id, &format!("{context}: anchored offset overflows"))
        });
    }
    let magnitude = usize::try_from(plus.unsigned_abs())
        .map_err(|_| format_error(format_id, &format!("{context}: `plus` is too large")))?;
    return base.checked_sub(magnitude).ok_or_else(|| {
        format_error(
            format_id,
            &format!("{context}: anchored offset moves before the start of the save"),
        )
    });
}

fn resolve_anchors(format: &FormatSchema, bytes: &[u8]) -> Result<ResolvedAnchors, AppError>
{
    let mut positions = BTreeMap::new();
    let mut listed = Vec::new();
    for anchor in &format.anchor
    {
        let marker = anchor.marker.as_bytes();
        let mut bases = Vec::new();
        for (start, window) in bytes.windows(marker.len()).enumerate()
        {
            if window != marker
            {
                continue;
            }
            let offset = match anchor.position
            {
                AnchorPosition::After => start.checked_add(marker.len()).ok_or_else(|| {
                    format_error(&format.id, &format!("anchor `{}` offset overflows", anchor.id))
                })?,
                AnchorPosition::Before => start,
            };
            bases.push(offset);
        }
        if bases.is_empty()
        {
            return Err(format_error(
                &format.id,
                &format!("anchor `{}` marker `{}` was not found", anchor.id, anchor.marker),
            ));
        }
        for (index, offset) in bases.iter().enumerate()
        {
            listed.push(ResolvedAnchor {
                id: anchor.id.clone(),
                index,
                offset: *offset,
            });
        }
        positions.insert(anchor.id.clone(), bases);
    }
    return Ok(ResolvedAnchors { positions, listed });
}

