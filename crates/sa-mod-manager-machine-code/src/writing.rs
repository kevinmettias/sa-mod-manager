//! Text as an instruction. There is no table of forms here: every form the processor has
//! for a word is tried with what was written behind it, and the shortest that fits is taken.

mod operands;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::operands::PlainNumbers;

use self::operands::{Memory, Operand};
use crate::Width;
use iced_x86::{Code, Encoder, Instruction, MemorySize, Mnemonic, OpCodeOperandKind, OpKind, Register};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Taken for a memory operand whose width neither it nor a register says.
const USUAL_BYTES: usize = 4;

/// What the text may name, and how it writes numbers.
pub struct Naming<'names>
{
    /// The place that a name stands for.
    pub place_of: &'names dyn Fn(&str) -> Option<u64>,
    pub numbers: PlainNumbers,
}

/// Every form of every word there is.
fn forms(word: &str) -> &'static [Code]
{
    static FORMS: OnceLock<HashMap<String, Vec<Code>>> = OnceLock::new();
    let forms = FORMS.get_or_init(|| {
        let mut forms: HashMap<String, Vec<Code>> = HashMap::new();
        for code in Code::values().filter(|code| return code.mnemonic() != Mnemonic::INVALID && code.op_code().is_instruction())
        {
            // The first 486 had forms that no processor since has.
            if !format!("{code:?}").contains("486")
            {
                forms.entry(format!("{:?}", code.mnemonic()).to_ascii_lowercase()).or_default().push(code);
            }
        }
        return forms;
    });
    return forms.get(word).map_or(&[], Vec::as_slice);
}

/// The word by which a condition or a return is known here. People write several.
fn usual_word(word: &str) -> String
{
    let condition = |rest: &str| {
        // dispatch-table: allow: the other names of the processor's conditions
        return match rest
        {
            "z" => "e",
            "nz" => "ne",
            "c" | "nae" => "b",
            "nc" | "nb" => "ae",
            "na" => "be",
            "nbe" => "a",
            "nge" => "l",
            "nl" => "ge",
            "ng" => "le",
            "nle" => "g",
            "pe" => "p",
            "po" => "np",
            other => other,
        }
        .to_string();
    };
    // dispatch-table: allow: words that two assemblers write differently
    let same = match word
    {
        "retn" => "ret",
        "fwait" => "wait",
        "xlat" => "xlatb",
        "pusha" => "pushad",
        "popa" => "popad",
        _ => "",
    };
    if !same.is_empty()
    {
        return same.to_string();
    }
    for head in ["cmov", "set", "j"]
    {
        if let Some(rest) = word.strip_prefix(head).filter(|_| return forms(word).is_empty())
        {
            return format!("{head}{}", condition(rest));
        }
    }
    return word.to_string();
}

/// A jump or a call in a 64-bit program to a place that the usual form does not reach, which is 2 GB away.
/// The whole address stands behind it, so it takes 14 or 16 bytes. Nothing for any other instruction.
#[must_use]
pub fn far_leap_bytes(text: &str, width: Width, naming: &Naming) -> Option<Vec<u8>>
{
    /// `jmp [next]`
    const JUMP: &[u8] = &[0xFF, 0x25, 0, 0, 0, 0];
    /// `call [behind the jump]`, and a jump over the address
    const CALL: &[u8] = &[0xFF, 0x15, 2, 0, 0, 0, 0xEB, 8];
    let (word, goal) = text.trim().split_once(char::is_whitespace)?;
    let start = [("jmp", JUMP), ("call", CALL)].into_iter().find(|(name, _)| return word.eq_ignore_ascii_case(name))?.1;
    let goal = operands::parse(goal.trim(), width, naming).ok()?;
    let [Operand::Number(place)] = goal[..] else
    {
        return None;
    };
    let place = u64::try_from(place).ok().filter(|_| return width == Width::Bits64)?;
    return Some([start, &place.to_le_bytes()].concat());
}

/// The bytes of one instruction that will stand at `at`.
///
/// # Errors
/// When the text is no instruction, or none that this width of program has.
pub fn instruction_bytes(text: &str, at: u64, width: Width, naming: &Naming) -> Result<Vec<u8>, String>
{
    let mut rest = text.trim();
    let mut prefixes = Vec::new();
    let word = loop
    {
        let (word, behind) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        rest = behind.trim();
        let word = word.to_ascii_lowercase();
        if !matches!(word.as_str(), "lock" | "rep" | "repe" | "repz" | "repne" | "repnz") || rest.is_empty()
        {
            break usual_word(&word);
        }
        prefixes.push(word);
    };
    let forms = forms(&word);
    if forms.is_empty()
    {
        return Err(format!("`{word}` is no instruction"));
    }
    let operands = operands::parse(rest, width, naming)?;
    let encoded = |operands: &[Operand]| return encoded_forms(forms, operands, &prefixes, at, width);
    let mut fitting = encoded(&operands);
    let mut others = same_said_otherwise(&word, &operands).into_iter();
    while fitting.is_empty()
    {
        let Some(other) = others.next() else
        {
            break;
        };
        fitting = encoded(&other);
    }
    let has_open_width = operands.iter().any(|operand| return matches!(operand, Operand::Memory(memory) if memory.bytes.is_none()));
    let first_width = fitting.first().map(|(bytes, _)| return *bytes);
    let is_open = has_open_width && fitting.iter().any(|(bytes, _)| return Some(*bytes) != first_width);
    if is_open && fitting.iter().any(|(bytes, _)| return *bytes == USUAL_BYTES)
    {
        fitting.retain(|(bytes, _)| return *bytes == USUAL_BYTES);
    }
    else if is_open
    {
        // One that needs a prefix for its width is not the one that is meant.
        let shortest = fitting.iter().map(|(_, bytes)| return bytes.len()).min();
        fitting.retain(|(_, bytes)| return Some(bytes.len()) == shortest);
        if fitting.len() > 1
        {
            return Err(format!("`{text}` does not say how much memory it means; write `byte ptr`, `word ptr` or `qword ptr` before the bracket"));
        }
    }
    let shortest = fitting.into_iter().map(|(_, bytes)| return bytes).min_by_key(Vec::len);
    return shortest.ok_or_else(|| return format!("`{word}` cannot be used with `{rest}`"));
}

/// The operands in the ways the processor has them, where people leave one out or turn two round.
fn same_said_otherwise(word: &str, operands: &[Operand]) -> Vec<Vec<Operand>>
{
    let first_float = Operand::Register(Register::ST0);
    return match (word, operands)
    {
        // `imul eax,5` multiplies into the register it reads.
        ("imul", [first @ Operand::Register(_), number @ Operand::Number(_)]) => vec![vec![*first, *first, *number]],
        ("aad" | "aam", []) => vec![vec![Operand::Number(10)]],
        ("xchg" | "test", [first, second]) => vec![vec![*second, *first]],
        (_, [own @ Operand::Register(register)]) if register.is_st() => vec![vec![first_float, *own], vec![*own, first_float]],
        _ => Vec::new(),
    };
}

/// Every form that takes these operands, with how much memory it means and its bytes.
fn encoded_forms(forms: &[Code], operands: &[Operand], prefixes: &[String], at: u64, width: Width) -> Vec<(usize, Vec<u8>)>
{
    let mut fitting = Vec::new();
    for code in forms
    {
        let Some(mut instruction) = form(*code, operands, width) else
        {
            continue;
        };
        for prefix in prefixes
        {
            match prefix.as_str()
            {
                "lock" => instruction.set_has_lock_prefix(true),
                "repne" | "repnz" => instruction.set_has_repne_prefix(true),
                _ => instruction.set_has_rep_prefix(true),
            }
        }
        let mut encoder = Encoder::new(width.bits());
        if encoder.encode(&instruction, at).is_ok()
        {
            fitting.push((memory_bytes(*code), encoder.take_buffer()));
        }
    }
    return fitting;
}

fn memory_bytes(code: Code) -> usize
{
    return code.op_code().memory_size().size();
}

/// The instruction of this form with these operands, when they are of the kinds it takes.
fn form(code: Code, operands: &[Operand], width: Width) -> Option<Instruction>
{
    let shape = code.op_code();
    let is_there = if width == Width::Bits32 { shape.mode32() } else { shape.mode64() };
    if !is_there
    {
        return None;
    }
    let mut instruction = Instruction::default();
    instruction.set_code(code);
    let kinds: Vec<OpCodeOperandKind> = (0..shape.op_count()).map(|index| return shape.op_kind(index)).collect();
    if operands.is_empty() && !kinds.is_empty()
    {
        return kinds.iter().zip(0..).all(|(kind, index)| return set_implied(&mut instruction, index, *kind, width)).then_some(instruction);
    }
    if operands.len() != kinds.len()
    {
        return None;
    }
    for ((operand, kind), index) in operands.iter().zip(&kinds).zip(0..)
    {
        let is_set = match operand
        {
            Operand::Register(register) => set_register(&mut instruction, index, *kind, *register),
            Operand::Memory(memory) => set_memory(&mut instruction, index, *kind, memory, shape.memory_size(), width),
            Operand::Number(number) => set_number(&mut instruction, index, *kind, *number, width),
        };
        if !is_set
        {
            return None;
        }
    }
    return Some(instruction);
}

/// What an instruction like `movsd` or `stosb` works on without saying so.
fn set_implied(instruction: &mut Instruction, index: u32, kind: OpCodeOperandKind, width: Width) -> bool
{
    let is_wide = width == Width::Bits64;
    let place = match kind
    {
        OpCodeOperandKind::seg_rBX_al => {
            instruction.set_memory_base(if is_wide { Register::RBX } else { Register::EBX });
            instruction.set_memory_index(Register::AL);
            OpKind::Memory
        }
        OpCodeOperandKind::es_rDI => if is_wide { OpKind::MemoryESRDI } else { OpKind::MemoryESEDI },
        OpCodeOperandKind::seg_rSI => if is_wide { OpKind::MemorySegRSI } else { OpKind::MemorySegESI },
        OpCodeOperandKind::al => return set_register(instruction, index, kind, Register::AL),
        OpCodeOperandKind::ax => return set_register(instruction, index, kind, Register::AX),
        OpCodeOperandKind::eax => return set_register(instruction, index, kind, Register::EAX),
        OpCodeOperandKind::rax => return set_register(instruction, index, kind, Register::RAX),
        OpCodeOperandKind::dx => return set_register(instruction, index, kind, Register::DX),
        OpCodeOperandKind::st0 => return set_register(instruction, index, kind, Register::ST0),
        OpCodeOperandKind::sti_opcode => return set_register(instruction, index, kind, Register::ST1),
        _ => return false,
    };
    instruction.set_op_kind(index, place);
    return true;
}

fn set_register(instruction: &mut Instruction, index: u32, kind: OpCodeOperandKind, register: Register) -> bool
{
    use OpCodeOperandKind as Kind;
    // Only one register will do for some, and any of a family for the others.
    let only = match kind
    {
        Kind::al => Some(Register::AL),
        Kind::cl => Some(Register::CL),
        Kind::ax => Some(Register::AX),
        Kind::dx => Some(Register::DX),
        Kind::eax => Some(Register::EAX),
        Kind::rax => Some(Register::RAX),
        Kind::st0 => Some(Register::ST0),
        Kind::es => Some(Register::ES),
        Kind::cs => Some(Register::CS),
        Kind::ss => Some(Register::SS),
        Kind::ds => Some(Register::DS),
        Kind::fs => Some(Register::FS),
        Kind::gs => Some(Register::GS),
        _ => None,
    };
    let is_fitting = only.map_or_else(|| return is_of_family(kind, register), |only| return only == register);
    if is_fitting
    {
        instruction.set_op_kind(index, OpKind::Register);
        instruction.set_op_register(index, register);
    }
    return is_fitting;
}

fn is_of_family(kind: OpCodeOperandKind, register: Register) -> bool
{
    use OpCodeOperandKind as Kind;
    return match kind
    {
        Kind::r8_or_mem | Kind::r8_reg | Kind::r8_opcode => register.is_gpr8(),
        Kind::r16_or_mem | Kind::r16_reg | Kind::r16_reg_mem | Kind::r16_rm | Kind::r16_opcode => register.is_gpr16(),
        Kind::r32_or_mem | Kind::r32_reg | Kind::r32_reg_mem | Kind::r32_rm | Kind::r32_opcode | Kind::r32_vvvv => register.is_gpr32(),
        Kind::r64_or_mem | Kind::r64_reg | Kind::r64_reg_mem | Kind::r64_rm | Kind::r64_opcode | Kind::r64_vvvv => register.is_gpr64(),
        Kind::mm_or_mem | Kind::mm_reg | Kind::mm_rm => register.is_mm(),
        Kind::xmm_or_mem | Kind::xmm_reg | Kind::xmm_rm | Kind::xmm_vvvv | Kind::xmm_is4 | Kind::xmm_is5 => register.is_xmm(),
        Kind::ymm_or_mem | Kind::ymm_reg | Kind::ymm_rm | Kind::ymm_vvvv | Kind::ymm_is4 | Kind::ymm_is5 => register.is_ymm(),
        Kind::seg_reg => register.is_segment_register(),
        Kind::cr_reg => register.is_cr(),
        Kind::dr_reg => register.is_dr(),
        Kind::sti_opcode => register.is_st(),
        _ => false,
    };
}

fn set_memory(instruction: &mut Instruction, index: u32, kind: OpCodeOperandKind, memory: &Memory, size: MemorySize, width: Width) -> bool
{
    use OpCodeOperandKind as Kind;
    let is_fitting = matches!(
        kind,
        Kind::mem | Kind::mem_offs | Kind::r8_or_mem | Kind::r16_or_mem | Kind::r32_or_mem | Kind::r64_or_mem | Kind::mm_or_mem | Kind::xmm_or_mem | Kind::ymm_or_mem
    );
    // `lea` and the like say nothing about the width, so whatever is written fits.
    let is_width_right = memory.bytes.is_none_or(|bytes| return size.size() == bytes || size.size() == 0);
    if !is_fitting || !is_width_right || (kind == Kind::mem_offs && memory.has_registers())
    {
        return false;
    }
    instruction.set_op_kind(index, OpKind::Memory);
    instruction.set_segment_prefix(memory.segment);
    instruction.set_memory_base(memory.base);
    instruction.set_memory_index(memory.index);
    instruction.set_memory_index_scale(memory.scale);
    instruction.set_memory_displacement64(memory.place);
    let is_alone = !memory.has_registers();
    if is_alone && width == Width::Bits64 && kind != Kind::mem_offs && memory.segment == Register::None
    {
        // A place on its own does not fit into four bytes there, so it is counted from the instruction.
        instruction.set_memory_base(Register::RIP);
    }
    let whole = u32::try_from(width.pointer_bytes()).unwrap_or(4);
    // One stands for the shortest that holds it.
    instruction.set_memory_displ_size(if is_alone { whole } else { u32::from(memory.place != 0) });
    return true;
}

fn set_number(instruction: &mut Instruction, index: u32, kind: OpCodeOperandKind, number: i128, width: Width) -> bool
{
    use OpCodeOperandKind as Kind;
    let within = |least: i128, most: i128| return (least..=most).contains(&number);
    let narrow = within(i128::from(i8::MIN), i128::from(i8::MAX));
    let wide_bits = if width == Width::Bits32 { u32::BITS } else { u64::BITS };
    // `0xFFFFFFFF` is -1 for a program of 32 bits, and fits into one byte that is widened.
    let as_signed = |bits: u32| {
        let count = 1_i128.checked_shl(bits).unwrap_or(i128::MAX);
        return if number >= count / 2 && number < count { number.saturating_sub(count) } else { number };
    };
    let is_narrow_as = |bits: u32| return (i128::from(i8::MIN)..=i128::from(i8::MAX)).contains(&as_signed(bits));
    let is_second = index == 1 && instruction.op0_kind() != OpKind::Register && instruction.op0_kind() != OpKind::Memory;
    let (is_fitting, own) = match kind
    {
        Kind::imm8 if is_second => (within(0, i128::from(u8::MAX)), OpKind::Immediate8_2nd),
        Kind::imm8 => (within(i128::from(i8::MIN), i128::from(u8::MAX)), OpKind::Immediate8),
        Kind::imm8_const_1 => (number == 1, OpKind::Immediate8),
        Kind::imm8sex16 => (narrow || is_narrow_as(u16::BITS), OpKind::Immediate8to16),
        Kind::imm8sex32 => (narrow || is_narrow_as(u32::BITS), OpKind::Immediate8to32),
        Kind::imm8sex64 => (narrow || is_narrow_as(u64::BITS), OpKind::Immediate8to64),
        Kind::imm16 => (within(i128::from(i16::MIN), i128::from(u16::MAX)), OpKind::Immediate16),
        Kind::imm32 => (within(i128::from(i32::MIN), i128::from(u32::MAX)), OpKind::Immediate32),
        Kind::imm32sex64 => ((i128::from(i32::MIN)..=i128::from(i32::MAX)).contains(&as_signed(u64::BITS)), OpKind::Immediate32to64),
        Kind::imm64 => (within(i128::from(i64::MIN), i128::from(u64::MAX)), OpKind::Immediate64),
        Kind::br32_1 | Kind::br32_4 => (within(0, i128::from(u32::MAX)), OpKind::NearBranch32),
        Kind::br64_1 | Kind::br64_4 => (within(0, i128::from(u64::MAX)), OpKind::NearBranch64),
        _ => (false, OpKind::Register),
    };
    if !is_fitting
    {
        return false;
    }
    let raw = u64::from_le_bytes(*number.to_le_bytes().first_chunk().unwrap_or(&[0; 8]));
    let signed = i64::from_le_bytes(as_signed(wide_bits).to_le_bytes().first_chunk().copied().unwrap_or_default());
    let [low, second, third, fourth, ..] = raw.to_le_bytes();
    instruction.set_op_kind(index, own);
    match own
    {
        OpKind::Immediate8 => instruction.set_immediate8(low),
        OpKind::Immediate8_2nd => instruction.set_immediate8_2nd(low),
        OpKind::Immediate8to16 => instruction.set_immediate8to16(i16::from(low.cast_signed())),
        OpKind::Immediate8to32 => instruction.set_immediate8to32(i32::from(low.cast_signed())),
        OpKind::Immediate8to64 => instruction.set_immediate8to64(i64::from(low.cast_signed())),
        OpKind::Immediate16 => instruction.set_immediate16(u16::from_le_bytes([low, second])),
        OpKind::Immediate32 => instruction.set_immediate32(u32::from_le_bytes([low, second, third, fourth])),
        OpKind::Immediate32to64 => instruction.set_immediate32to64(signed),
        OpKind::Immediate64 => instruction.set_immediate64(raw),
        OpKind::NearBranch32 => instruction.set_near_branch32(u32::from_le_bytes([low, second, third, fourth])),
        _ => instruction.set_near_branch64(raw),
    }
    return true;
}
