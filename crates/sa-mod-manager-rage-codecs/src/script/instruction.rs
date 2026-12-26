//! One instruction of a compiled script and what stands behind its opcode.

use crate::{CodecError, read_u32, to_usize};

/// The bytes of a switch over 255 cases, the longest instruction there is.
pub(super) const LONGEST: usize = 2 + 255 * CASE_BYTES;
/// A switch case: its value and where its code is.
const CASE_BYTES: usize = 8;

pub(super) mod opcode
{
    pub(in crate::script) const ADD: u8 = 1;
    pub(in crate::script) const SUBTRACT: u8 = 2;
    pub(in crate::script) const REMAINDER: u8 = 5;
    pub(in crate::script) const NOT: u8 = 6;
    pub(in crate::script) const NEGATE_INTEGER: u8 = 7;
    pub(in crate::script) const EQUAL: u8 = 8;
    pub(in crate::script) const AT_MOST: u8 = 13;
    pub(in crate::script) const ADD_FLOATS: u8 = 14;
    pub(in crate::script) const SUBTRACT_FLOATS: u8 = 15;
    pub(in crate::script) const MULTIPLY_FLOATS: u8 = 16;
    pub(in crate::script) const DIVIDE_FLOATS: u8 = 17;
    pub(in crate::script) const FLOAT_REMAINDER: u8 = 18;
    pub(in crate::script) const NEGATE_FLOAT: u8 = 19;
    pub(in crate::script) const FLOAT_EQUAL: u8 = 20;
    pub(in crate::script) const FLOAT_AT_MOST: u8 = 25;
    pub(in crate::script) const ADD_VECTORS: u8 = 26;
    pub(in crate::script) const DIVIDE_VECTORS: u8 = 29;
    pub(in crate::script) const NEGATE_VECTOR: u8 = 30;
    pub(in crate::script) const AND: u8 = 31;
    pub(in crate::script) const EXCLUSIVE_OR: u8 = 33;
    pub(in crate::script) const JUMP: u8 = 34;
    pub(in crate::script) const JUMP_IF_FALSE: u8 = 35;
    pub(in crate::script) const JUMP_IF_TRUE: u8 = 36;
    pub(in crate::script) const INTEGER_TO_FLOAT: u8 = 37;
    pub(in crate::script) const FLOAT_TO_INTEGER: u8 = 38;
    pub(in crate::script) const REPEAT_AS_VECTOR: u8 = 39;
    pub(in crate::script) const PUSH_SHORT: u8 = 40;
    pub(in crate::script) const PUSH_INTEGER: u8 = 41;
    pub(in crate::script) const PUSH_FLOAT: u8 = 42;
    pub(in crate::script) const DUPLICATE: u8 = 43;
    pub(in crate::script) const DROP: u8 = 44;
    pub(in crate::script) const NATIVE_CALL: u8 = 45;
    pub(in crate::script) const SCRIPT_CALL: u8 = 46;
    pub(in crate::script) const ENTER: u8 = 47;
    pub(in crate::script) const RETURN: u8 = 48;
    pub(in crate::script) const READ_WORD: u8 = 49;
    pub(in crate::script) const STORE_WORD: u8 = 50;
    pub(in crate::script) const STORE_AND_KEEP_ADDRESS: u8 = 51;
    pub(in crate::script) const LOAD_WORDS: u8 = 52;
    pub(in crate::script) const STORE_WORDS: u8 = 53;
    pub(in crate::script) const FIRST_FRAME_ADDRESS: u8 = 54;
    pub(in crate::script) const LAST_FRAME_ADDRESS: u8 = 61;
    pub(in crate::script) const FRAME_ADDRESS: u8 = 62;
    pub(in crate::script) const LOCAL_ADDRESS: u8 = 63;
    pub(in crate::script) const GLOBAL_ADDRESS: u8 = 64;
    pub(in crate::script) const ELEMENT_ADDRESS: u8 = 65;
    pub(in crate::script) const SWITCH: u8 = 66;
    pub(in crate::script) const PUSH_STRING: u8 = 67;
    pub(in crate::script) const PUSH_NO_TEXT: u8 = 68;
    pub(in crate::script) const STORE_TEXT: u8 = 69;
    pub(in crate::script) const NUMBER_TO_TEXT: u8 = 70;
    pub(in crate::script) const APPEND_NUMBER: u8 = 72;
    pub(in crate::script) const READ_PROTECTED: u8 = 76;
    pub(in crate::script) const STORE_PROTECTED: u8 = 77;
    pub(in crate::script) const ADDRESS_OF_PROTECTED: u8 = 78;
    pub(in crate::script) const LAST_NAMED: u8 = 79;
    /// Opcodes from here on push `opcode - SMALL_INTEGER_ZERO`.
    pub(in crate::script) const SMALL_INTEGER_ZERO: i32 = 96;
}

/// An instruction with the bytes that belong to it.
pub(super) struct Instruction<'a>
{
    pub(super) opcode: u8,
    operand: &'a [u8],
}

impl<'a> Instruction<'a>
{
    /// The instruction `code` starts with.
    pub(super) fn read(code: &'a [u8]) -> Result<Self, CodecError>
    {
        let (&opcode, after) = code.split_first().ok_or_else(super::truncated)?;
        let operand =
            after.get(..operand_length(opcode, after)?).ok_or_else(super::truncated)?;
        return Ok(Self { opcode, operand });
    }

    /// The bytes it takes in the code.
    pub(super) fn length(&self) -> usize
    {
        return self.operand.len().saturating_add(1);
    }

    pub(super) fn byte(&self, index: usize) -> usize
    {
        return self.operand.get(index).copied().map_or(0, usize::from);
    }

    pub(super) fn integer(&self) -> i32
    {
        return <[u8; 2]>::try_from(self.operand)
            .map_or_else(|_| self.word(0).cast_signed(), |short| i16::from_le_bytes(short).into());
    }

    pub(super) fn float(&self) -> f32
    {
        return f32::from_bits(self.word(0));
    }

    /// The text up to its closing zero.
    pub(super) fn text(&self) -> String
    {
        let bytes = self.operand.get(1..).unwrap_or(&[]);
        let text = bytes.split(|byte| *byte == 0).next().unwrap_or(&[]);
        return String::from_utf8_lossy(text).into_owned();
    }

    /// Where a jump or a call goes.
    pub(super) fn target(&self) -> Option<usize>
    {
        return to_usize(self.word(0)).ok();
    }

    /// The number a native function is called by.
    pub(super) fn native(&self) -> u32
    {
        return self.word(2);
    }

    /// The values a switch knows and where the code of each starts.
    pub(super) fn cases(&self) -> impl Iterator<Item = (i32, usize)>
    {
        return self.operand.get(1..).unwrap_or(&[]).chunks_exact(CASE_BYTES).filter_map(|case| {
            let target = to_usize(read_u32(case, 4)?).ok()?;
            return Some((read_u32(case, 0)?.cast_signed(), target));
        });
    }

    fn word(&self, offset: usize) -> u32
    {
        return read_u32(self.operand, offset).unwrap_or(0);
    }
}

/// The operand bytes after `opcode`; `after` starts with them.
fn operand_length(opcode: u8, after: &[u8]) -> Result<usize, CodecError>
{
    let counted = |bytes_each: usize| {
        let count = usize::from(after.first().copied().unwrap_or(0));
        return count.saturating_mul(bytes_each).saturating_add(1);
    };
    return match opcode
    {
        opcode::PUSH_SHORT | opcode::RETURN => Ok(2),
        opcode::JUMP..=opcode::JUMP_IF_TRUE
        | opcode::PUSH_INTEGER
        | opcode::PUSH_FLOAT
        | opcode::SCRIPT_CALL => Ok(4),
        opcode::NATIVE_CALL => Ok(6),
        opcode::ENTER => Ok(3),
        opcode::SWITCH => Ok(counted(CASE_BYTES)),
        opcode::PUSH_STRING => Ok(counted(1)),
        opcode::STORE_TEXT..=opcode::APPEND_NUMBER => Ok(1),
        0 => Err(CodecError::new("the script holds an unknown instruction")),
        _ => Ok(0),
    };
}
