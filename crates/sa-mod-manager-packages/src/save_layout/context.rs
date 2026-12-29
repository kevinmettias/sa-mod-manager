//! Anchor and location resolution shared by the layout interpreter and
//! checksum verification.

use crate::prelude::*;
use super::annotated::ResolvedAnchor;
use super::schema::{AnchorPosition, FormatSchema, LocationSchema};

/// One located marker occurrence table for a format.
pub(super) struct ResolvedAnchors
{
    positions: BTreeMap<String, Vec<usize>>,
    marker_lens: BTreeMap<String, usize>,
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

    pub(super) fn resolve(
        &self,
        location: &LocationSchema,
        context: &str,
        integers: Option<&BTreeMap<String, i64>>,
    ) -> Result<usize, AppError>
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
            LocationSchema::Anchored { anchor, index, plus, add } =>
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
                            "{context}: this needs the part `{anchor}` number {}, and the file has {} of them, so it was cut off or is damaged",
                            index.saturating_add(1),
                            bases.len()
                        ),
                    ));
                };
                let delta = signed_delta(
                    &self.format.id,
                    SignedTerms {
                        context,
                        plus: *plus,
                        add,
                        integers,
                    },
                )?;
                return apply_delta(&self.format.id, context, base, delta);
            }
        };
    }

    /// Whether the save has the part that a place is counted from. Only an `optional` one can
    /// be missing without an error.
    pub(super) fn has_part_of(&self, place: &LocationSchema) -> bool
    {
        return match place
        {
            LocationSchema::Anchored { anchor, index, .. } if self.format.anchor.iter().any(|known| return known.id == *anchor && known.optional) =>
            {
                self.anchors.positions.get(anchor).is_some_and(|found| return found.len() > *index)
            }
            _ => true,
        };
    }

    pub(super) fn span_end(
        &self,
        anchor: &str,
        index: usize,
        context: &str,
    ) -> Result<usize, AppError>
    {
        let Some(bases) = self.anchors.positions.get(anchor) else
        {
            return Err(format_error(
                &self.format.id,
                &format!("{context}: unknown anchor `{anchor}`"),
            ));
        };
        let Some(next) = bases.get(index.saturating_add(1)).copied() else
        {
            return Err(format_error(
                &self.format.id,
                &format!("{context}: anchor `{anchor}` has no occurrence after index {index}"),
            ));
        };
        let trim = self.anchors.marker_lens.get(anchor).copied().unwrap_or(0);
        return next.checked_sub(trim).ok_or_else(|| {
            format_error(&self.format.id, &format!("{context}: span end underflows"))
        });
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

struct SignedTerms<'a>
{
    context: &'a str,
    plus: i64,
    add: &'a [super::schema::AddTerm],
    integers: Option<&'a BTreeMap<String, i64>>,
}

fn signed_delta(format_id: &str, terms: SignedTerms<'_>) -> Result<i64, AppError>
{
    let context = terms.context;
    let mut delta = terms.plus;
    for term in terms.add
    {
        let Some(value) = terms.integers.and_then(|map| map.get(&term.field).copied()) else
        {
            return Err(format_error(
                format_id,
                &format!("{context}: offset term field `{}` was not resolved to an integer", term.field),
            ));
        };
        let contribution = value.checked_mul(term.mul).ok_or_else(|| {
            format_error(
                format_id,
                &format!("{context}: offset term field `{}` overflows", term.field),
            )
        })?;
        delta = delta.checked_add(contribution).ok_or_else(|| {
            format_error(format_id, &format!("{context}: offset overflows"))
        })?;
    }
    return Ok(delta);
}

fn apply_delta(format_id: &str, context: &str, base: usize, delta: i64) -> Result<usize, AppError>
{
    if delta >= 0
    {
        let offset = usize::try_from(delta)
            .map_err(|_| format_error(format_id, &format!("{context}: `plus` is too large")))?;
        return base.checked_add(offset).ok_or_else(|| {
            format_error(format_id, &format!("{context}: anchored offset overflows"))
        });
    }
    let magnitude = usize::try_from(delta.unsigned_abs())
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
    let mut marker_lens = BTreeMap::new();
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
        if bases.is_empty() && anchor.optional
        {
            continue;
        }
        if bases.is_empty()
        {
            return Err(format_error(
                &format.id,
                &format!("nothing in the file is marked `{}` as the part `{}` is, so it was cut off or is damaged", anchor.marker, anchor.id),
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
        let trim = match anchor.position
        {
            AnchorPosition::After => marker.len(),
            AnchorPosition::Before => 0,
        };
        marker_lens.insert(anchor.id.clone(), trim);
        positions.insert(anchor.id.clone(), bases);
    }
    return Ok(ResolvedAnchors { positions, marker_lens, listed });
}

