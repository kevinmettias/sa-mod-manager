//! `packed = true` on an array of `bits`: the elements follow one another bit by
//! bit, from the lowest bit of the first byte on, as games keep one flag for each
//! entry of a list.

use crate::prelude::*;
use super::annotated::FieldType;
use super::context::format_error;
use super::schema::{ArraySchema, CountSchema, FormatSchema};

const BITS_OF_A_BYTE: usize = 8;

/// Where the elements of a packed array lie. An element never crosses a byte.
#[derive(Clone, Copy, Debug)]
pub(super) struct PackedBits
{
    each: u8,
}

impl PackedBits
{
    /// Nothing for an array whose elements begin at a byte.
    pub(super) fn of(array: &ArraySchema) -> Option<Self>
    {
        return array.packed.then(|| return Self { each: array.element.bit_count.unwrap_or(1) });
    }

    /// How many bits an element has.
    pub(super) fn each(self) -> u8
    {
        return self.each;
    }

    /// The bytes that hold `count` elements.
    pub(super) fn bytes_for(self, count: usize) -> Option<usize>
    {
        return Some(count.checked_mul(usize::from(self.each))?.div_ceil(BITS_OF_A_BYTE));
    }

    /// The byte of an element, counted from the start of the array, and its lowest bit there.
    pub(super) fn place(self, index: usize) -> Option<(usize, u8)>
    {
        let bit = index.checked_mul(usize::from(self.each))?;
        return Some((bit.checked_div(BITS_OF_A_BYTE)?, u8::try_from(bit.checked_rem(BITS_OF_A_BYTE)?).ok()?));
    }
}

/// `packed` is for single bits, or for two or four of them, and leaves nothing else
/// to say about where an element lies.
pub(super) fn validate_packed(format: &FormatSchema, array: &ArraySchema) -> Result<(), AppError>
{
    let element = &array.element;
    let refusal = if element.kind != Some(FieldType::Bits)
    {
        "is for elements of `type = \"bits\"`"
    }
    else if !matches!(element.bit_count, None | Some(1 | 2 | 4))
    {
        "takes a `bit_count` of 1, 2 or 4, so that no element crosses a byte"
    }
    else if array.stride.is_some() || element.length.is_some() || element.bit_offset.is_some()
    {
        "takes no `stride`, `length` or `bit_offset`: each element follows the one before it"
    }
    else if matches!(array.count, CountSchema::UntilNext { .. })
    {
        "needs a `count` of elements, and `until_next` counts bytes"
    }
    else
    {
        return Ok(());
    };
    return Err(format_error(&format.id, &format!("array `{}`: `packed` {refusal}", array.path)));
}
