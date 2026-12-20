//! Walks SCM bytecode opcode by opcode, skipping each parameter's data by its type byte and stopping at anything it cannot size.

use super::opcode_database::OPCODE_NOT_FLAG_MASK;
use super::ScriptOpcodeDatabase;
use std::collections::BTreeSet;

pub(super) const OPCODE_BYTE_WIDTH: usize = 2;

pub(super) const PARAM_TYPE_INT32: u8 = 0x01;

pub(super) const PARAM_TYPE_GLOBAL_NUMBER_VAR: u8 = 0x02;

pub(super) const PARAM_TYPE_LOCAL_NUMBER_VAR: u8 = 0x03;

pub(super) const PARAM_TYPE_INT8: u8 = 0x04;

pub(super) const PARAM_TYPE_INT16: u8 = 0x05;

pub(super) const PARAM_TYPE_FLOAT32: u8 = 0x06;

pub(super) const PARAM_TYPE_GLOBAL_NUMBER_ARRAY: u8 = 0x07;

pub(super) const PARAM_TYPE_LOCAL_NUMBER_ARRAY: u8 = 0x08;

pub(super) const PARAM_TYPE_SHORT_STRING_IMMEDIATE: u8 = 0x09;

pub(super) const PARAM_TYPE_GLOBAL_SHORT_STRING_VAR: u8 = 0x0A;

pub(super) const PARAM_TYPE_LOCAL_SHORT_STRING_VAR: u8 = 0x0B;

pub(super) const PARAM_TYPE_GLOBAL_SHORT_STRING_ARRAY: u8 = 0x0C;

pub(super) const PARAM_TYPE_LOCAL_SHORT_STRING_ARRAY: u8 = 0x0D;

pub(super) const PARAM_TYPE_VARIABLE_STRING: u8 = 0x0E;

pub(super) const PARAM_TYPE_LONG_STRING_IMMEDIATE: u8 = 0x0F;

pub(super) const PARAM_TYPE_GLOBAL_LONG_STRING_VAR: u8 = 0x10;

pub(super) const PARAM_TYPE_LOCAL_LONG_STRING_VAR: u8 = 0x11;

pub(super) const PARAM_TYPE_GLOBAL_LONG_STRING_ARRAY: u8 = 0x12;

pub(super) const PARAM_TYPE_LOCAL_LONG_STRING_ARRAY: u8 = 0x13;

pub(super) const PARAM_WIDTH_INT8: usize = 1;

pub(super) const PARAM_WIDTH_WORD: usize = 2;

pub(super) const PARAM_WIDTH_DWORD: usize = 4;

pub(super) const PARAM_WIDTH_ARRAY: usize = 6;

pub(super) const PARAM_WIDTH_SHORT_STRING: usize = 8;

pub(super) const PARAM_WIDTH_LONG_STRING: usize = 16;

/// Walk the bytecode, recording each opcode_bytes used. Returns whether it reached the
/// end cleanly; a `false` means an unknown opcode_bytes or parameter type stopped it.
pub(super) fn should_collect_opcodes(bytes: &[u8], db: &ScriptOpcodeDatabase, used: &mut BTreeSet<u16>) -> bool
{
    let mut pos = 0usize;
    // A trailing 0/1 byte is a clean end (an opcode_bytes needs two bytes).
    while let Some(opcode_word) = bytes
        .get(pos..)
        .and_then(|rest| rest.first_chunk::<OPCODE_BYTE_WIDTH>())
    {
        let opcode_bytes = u16::from_le_bytes(*opcode_word);
        pos = pos.saturating_add(OPCODE_BYTE_WIDTH);
        // The high bit is the "not" flag on conditional opcodes; mask for lookup.
        let masked = opcode_bytes & OPCODE_NOT_FLAG_MASK;
        let Some(sig) = db.get(masked) else {
            return false;
        };
        used.insert(masked);
        if sig.is_variadic
        {
            if !should_skip_variadic_parameters(bytes, &mut pos)
            {
                return false;
            }
        }
        else if !should_skip_fixed_parameters(bytes, &mut pos, sig.num_params)
        {
            return false;
        }
    }
    return true;
}

/// Skip a variadic parameter list, terminated by a `0x00` (EOL) type byte.
pub(super) fn should_skip_variadic_parameters(bytes: &[u8], pos: &mut usize) -> bool
{
    while let Some(&type_byte) = bytes.get(*pos)
    {
        *pos = pos.saturating_add(1);
        if type_byte == 0x00
        {
            return true;
        }
        if !should_skip_parameter_payload(type_byte, bytes, pos)
        {
            return false;
        }
    }
    return false;
}

/// Skip a fixed number of parameters. Returns false on a truncated or
/// unrecognized parameter.
pub(super) fn should_skip_fixed_parameters(bytes: &[u8], pos: &mut usize, num_params: u16) -> bool
{
    for _ in 0..num_params
    {
        if !should_skip_one_parameter(bytes, pos)
        {
            return false;
        }
    }
    return true;
}

/// Read one parameter's type byte and skip its data.
pub(super) fn should_skip_one_parameter(bytes: &[u8], pos: &mut usize) -> bool
{
    let Some(&type_byte) = bytes.get(*pos) else {
        return false;
    };
    *pos = pos.saturating_add(1);
    return should_skip_parameter_payload(type_byte, bytes, pos);
}

/// Advance `pos` past the data of a parameter whose type byte was already read.
/// Returns false for an unknown type byte or a truncated variable-length string.
pub(super) fn should_skip_parameter_payload(type_byte: u8, bytes: &[u8], pos: &mut usize) -> bool
{
    // GTA SA SCM parameter data sizes, keyed by the data-type byte.
    let size = match type_byte {
        PARAM_TYPE_INT32 => PARAM_WIDTH_DWORD, // int32 immediate
        PARAM_TYPE_GLOBAL_NUMBER_VAR | PARAM_TYPE_LOCAL_NUMBER_VAR => PARAM_WIDTH_WORD, // global / local number var
        PARAM_TYPE_INT8 => PARAM_WIDTH_INT8,  // int8 immediate
        PARAM_TYPE_INT16 => PARAM_WIDTH_WORD, // int16 immediate
        PARAM_TYPE_FLOAT32 => PARAM_WIDTH_DWORD, // float32 immediate
        PARAM_TYPE_GLOBAL_NUMBER_ARRAY | PARAM_TYPE_LOCAL_NUMBER_ARRAY => PARAM_WIDTH_ARRAY, // global / local number array
        PARAM_TYPE_SHORT_STRING_IMMEDIATE => PARAM_WIDTH_SHORT_STRING, // immediate 8-byte string
        PARAM_TYPE_GLOBAL_SHORT_STRING_VAR | PARAM_TYPE_LOCAL_SHORT_STRING_VAR => PARAM_WIDTH_WORD, // global / local short-string var
        PARAM_TYPE_GLOBAL_SHORT_STRING_ARRAY | PARAM_TYPE_LOCAL_SHORT_STRING_ARRAY => {
            PARAM_WIDTH_ARRAY
        } // global / local short-string array
        PARAM_TYPE_VARIABLE_STRING => {
            // Variable-length string: one length byte, then that many chars.
            let Some(&len) = bytes.get(*pos) else {
                return false;
            };
            PARAM_WIDTH_INT8 + len as usize
        }
        PARAM_TYPE_LONG_STRING_IMMEDIATE => PARAM_WIDTH_LONG_STRING, // immediate 16-byte string
        PARAM_TYPE_GLOBAL_LONG_STRING_VAR | PARAM_TYPE_LOCAL_LONG_STRING_VAR => PARAM_WIDTH_WORD, // global / local long-string var
        PARAM_TYPE_GLOBAL_LONG_STRING_ARRAY | PARAM_TYPE_LOCAL_LONG_STRING_ARRAY => {
            PARAM_WIDTH_ARRAY
        } // global / local long-string array
        _ => return false, // unknown/unsupported type: bail
    };
    let Some(end) = pos.checked_add(size) else
    {
        return false;
    };
    *pos = end;
    return end <= bytes.len();
}
