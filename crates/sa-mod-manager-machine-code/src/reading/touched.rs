//! The place in memory that an instruction works on, which is known only while the registers are.

use crate::Width;
use iced_x86::{Decoder, DecoderOptions, MemorySize, Mnemonic, OpKind, Register};

/// Members of a thing are no further from its beginning than this.
const LARGEST_THING: u64 = 0x1_0000;

/// What an instruction works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touched
{
    pub at: u64,
    /// How long the value is. Where it is several side by side, the first of them.
    pub length: usize,
    /// It is a number with a point.
    pub is_real: bool,
    /// How far from the register it is, as in `[esi+0x540]`, and what the register says: where the thing most
    /// likely begins that the value is a part of. Nothing for what stands on the stack or at a fixed place, and
    /// where the register leads to the value itself.
    pub part_of: Option<(u64, u64)>,
}

/// What the instruction in `bytes`, which stands at `at`, works on. `register` says what is in a register, by its
/// name in small letters. Nothing for an instruction that uses no memory, or only through the stack.
#[must_use]
pub fn touched(bytes: &[u8], at: u64, width: Width, register: &dyn Fn(&str) -> Option<u64>) -> Option<Touched>
{
    let instruction = Decoder::with_ip(width.bits(), bytes, at, DecoderOptions::NONE).decode();
    let value = |of: Register| return register(&format!("{of:?}").to_lowercase());
    if instruction.is_invalid() || matches!(instruction.mnemonic(), Mnemonic::Lea | Mnemonic::Nop) || matches!(instruction.segment_prefix(), Register::FS | Register::GS)
    {
        return None;
    }
    let size = instruction.memory_size().element_type();
    let length = size.size();
    let is_real = matches!(size, MemorySize::Float32 | MemorySize::Float64);
    let kinds: Vec<OpKind> = (0..instruction.op_count()).map(|index| return instruction.op_kind(index)).collect();
    if !kinds.contains(&OpKind::Memory)
    {
        // Instructions for a row of values name no place: it stands in one of two registers. What is written matters more.
        let row = kinds.iter().find_map(|kind| return match kind
        {
            OpKind::MemoryESEDI => Some(Register::EDI),
            OpKind::MemoryESRDI => Some(Register::RDI),
            _ => None,
        });
        let read = || return kinds.iter().find_map(|kind| return match kind
        {
            OpKind::MemorySegESI => Some(Register::ESI),
            OpKind::MemorySegRSI => Some(Register::RSI),
            _ => None,
        });
        return Some(Touched { at: value(row.or_else(read)?)?, length, is_real, part_of: None });
    }
    let (base, index, away) = (instruction.memory_base(), instruction.memory_index(), instruction.memory_displacement64());
    let from = match base
    {
        // The place that is counted from the instruction itself is given as a whole.
        Register::None | Register::RIP => 0,
        base => value(base)?,
    };
    let into = if index == Register::None { 0 } else { value(index)?.wrapping_mul(u64::from(instruction.memory_index_scale())) };
    let whole = from.wrapping_add(into).wrapping_add(away);
    let is_thing = !matches!(base, Register::None | Register::RIP | Register::ESP | Register::RSP | Register::EBP) && (1..LARGEST_THING).contains(&away);
    return Some(Touched {
        at: if width == Width::Bits32 { whole & 0xFFFF_FFFF } else { whole },
        length,
        is_real,
        part_of: is_thing.then_some((away, from)),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn told(bytes: &[u8], width: Width) -> Option<Touched>
    {
        let registers = [("eax", 0x10), ("esi", 0x200_0000), ("edi", 0x300_0000), ("esp", 0x90_0000), ("rax", 3), ("rsi", 0x7FF0_0000_1000), ("r9", 0x100)];
        return touched(bytes, 0x40_1000, width, &|name| return registers.iter().find(|(own, _)| return *own == name).map(|(_, value)| return *value));
    }

    #[test]
    fn the_place_comes_from_the_registers()
    {
        let whole = |at: u64, length: usize, part_of: Option<(u64, u64)>| return Some(Touched { at, length, is_real: false, part_of });
        assert_eq!(told(&[0x89, 0x86, 0x40, 5, 0, 0], Width::Bits32), whole(0x200_0540, 4, Some((0x540, 0x200_0000))), "mov [esi+540h],eax");
        assert_eq!(told(&[0x8A, 0x04, 0x86], Width::Bits32), whole(0x200_0040, 1, None), "mov al,[esi+eax*4]");
        assert_eq!(told(&[0x8B, 0x04, 0x85, 0, 0x20, 0x40, 0], Width::Bits32), whole(0x40_2040, 4, None), "mov eax,[eax*4+402000h]");
        assert_eq!(told(&[0x8B, 0x44, 0x24, 8], Width::Bits32), whole(0x90_0008, 4, None), "mov eax,[esp+8], which is on the stack");
        assert_eq!(told(&[0xF3, 0xA5], Width::Bits32), whole(0x300_0000, 4, None), "rep movsd");
        assert_eq!(told(&[0x42, 0x8B, 0x44, 0x8E, 0x10], Width::Bits64), whole(0x7FF0_0000_1410, 4, Some((0x10, 0x7FF0_0000_1000))), "mov eax,[rsi+r9*4+10h]");
        assert_eq!(told(&[0x8B, 5, 0x10, 0, 0, 0], Width::Bits64), whole(0x40_1016, 4, None), "mov eax,[rip+10h]");
        let real = told(&[0xD9, 0x46, 0x10], Width::Bits32).expect("fld dword ptr [esi+10h]");
        assert!(real.is_real && real.length == 4 && real.at == 0x200_0010);
    }

    #[test]
    fn an_instruction_without_memory_works_on_nothing()
    {
        for (bytes, name) in [(&[0x03, 0xC1][..], "add eax,ecx"), (&[0x8D, 0x46, 0x10], "lea eax,[esi+10h]"), (&[0x0F, 0xFF], "none"), (&[0x64, 0xA1, 0, 0, 0, 0], "mov eax,fs:[0]")]
        {
            assert_eq!(told(bytes, Width::Bits32), None, "{name}");
        }
        assert_eq!(told(&[0x8B, 0x01], Width::Bits32), None, "mov eax,[ecx], and nobody knows ecx");
    }
}
