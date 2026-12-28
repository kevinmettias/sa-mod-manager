//! Which part of the map the player has uncovered. The game covers the rest of
//! its own map, and keeps for each of 128 by 128 squares how much of it is gone.

use crate::jooat::member_hash;
use crate::pso::{Block, Container, KIND_ARRAY};
use crate::{read_u16_be, read_u32_be};

/// The low bits of a pointer are the number of its block, from 1 on; the rest is
/// the place in it.
const BLOCK_BITS: u32 = 12;
const BLOCK_MASK: u32 = (1 << BLOCK_BITS) - 1;
/// From the pointer of an array to the number of its elements.
const COUNT_AT: usize = 8;
/// The byte of a square that is uncovered as a whole.
const WHOLE_SQUARE: u32 = 255;

/// The squares, one byte each, where they stand in the decrypted body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UncoveredSquares
{
    pub(crate) at: usize,
    pub(crate) count: usize,
    /// How many whole squares the uncovered parts make up together, rounded down.
    pub(crate) whole: u32,
}

impl UncoveredSquares
{
    pub(crate) fn find(container: &Container<'_>) -> Option<Self>
    {
        let name = member_hash("fogOfWar");
        let (holder, member) = container
            .blocks
            .iter()
            .find_map(|block| return Some((block, container.member(block.type_hash, name)?)))?;
        if member.kind != KIND_ARRAY
        {
            return None;
        }
        let array = holder.offset.checked_add(member.offset)?;
        let pointer = read_u32_be(container.body(), array)?;
        let count = usize::from(read_u16_be(container.body(), array.checked_add(COUNT_AT)?)?);
        let number = usize::try_from(pointer & BLOCK_MASK).ok()?.checked_sub(1)?;
        let Block { offset, length, .. } = *container.blocks.get(number)?;
        let within = usize::try_from(pointer >> BLOCK_BITS).ok()?;
        if count == 0 || within.checked_add(count)? > length
        {
            return None;
        }
        let at = offset.checked_add(within)?;
        let squares = container.body().get(at..at.checked_add(count)?)?;
        let sum = squares.iter().map(|square| return u32::from(*square)).sum::<u32>();
        return Some(Self { at, count, whole: sum / WHOLE_SQUARE });
    }
}
