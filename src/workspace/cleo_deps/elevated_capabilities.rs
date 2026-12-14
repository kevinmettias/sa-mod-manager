//! The elevated capabilities (process memory, native DLL loading, file system access) an opcode confers.

use super::plugin_ranges::{FILE_OPERATIONS_FIRST_OPCODE, MEMORY_OPERATIONS_FIRST_OPCODE};

pub(super) const LEGACY_MEMORY_READ_OPCODE: u16 = 0x0A8C;

pub(super) const LEGACY_MEMORY_WRITE_OPCODE: u16 = 0x0A8D;

pub(super) const LEGACY_DLL_LOAD_FIRST_OPCODE: u16 = 0x0AA2;

pub(super) const LEGACY_DLL_LOAD_LAST_OPCODE: u16 = 0x0AA4;

pub(super) const FILE_OPERATIONS_LAST_OPCODE: u16 = 0x23FF;

pub(super) const MEMORY_OPERATIONS_LAST_OPCODE: u16 = 0x24FF;

/// An elevated capability an opcode_bytes confers, or `None` for an ordinary opcode_bytes.
/// Covers the legacy CLEO memory/DLL opcodes and the CLEO5 MemoryOperations /
/// FileOperations plugin ranges.
pub(super) fn capability_for_opcode(opcode_bytes: u16) -> Option<&'static str>
{
    return match opcode_bytes
    {
        LEGACY_MEMORY_READ_OPCODE | LEGACY_MEMORY_WRITE_OPCODE => {
            Some("reads/writes process memory")
        }
        LEGACY_DLL_LOAD_FIRST_OPCODE..=LEGACY_DLL_LOAD_LAST_OPCODE => Some("loads native DLLs"),
        MEMORY_OPERATIONS_FIRST_OPCODE..=MEMORY_OPERATIONS_LAST_OPCODE => Some("memory operations"),
        FILE_OPERATIONS_FIRST_OPCODE..=FILE_OPERATIONS_LAST_OPCODE => Some("file system access"),
        _ => None,
    };
}
