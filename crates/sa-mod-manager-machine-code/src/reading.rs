//! Bytes as instructions.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod touched;

pub use self::touched::{Touched, touched};
use crate::Width;
use iced_x86::{Decoder, DecoderOptions, FlowControl, Formatter, MasmFormatter, OpKind, Register};

/// No instruction is longer.
pub const LONGEST: usize = 15;
/// So far back it is tried where the instructions before a place begin.
const REACH_BACK: usize = 64;

/// Where a program goes on after an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow
{
    Next,
    Jump,
    Branch,
    Call,
    Return,
    /// An interrupt, or bytes that are no instruction.
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction
{
    pub at: u64,
    pub bytes: Vec<u8>,
    /// As it is written, `mov eax,[ebx+0x10]`.
    pub text: String,
    pub flow: Flow,
    /// The place that a jump or a call goes to, where the instruction itself says so.
    pub target: Option<u64>,
    /// The fixed place in memory that is read or written.
    pub memory: Option<u64>,
    /// A number of at least four bytes in it, which can be the address of something.
    pub number: Option<u64>,
    /// Which of the bytes are places or large numbers, which differ from one version of a program to another.
    pub changeable: Vec<bool>,
}

fn formatter() -> MasmFormatter
{
    let mut formatter = MasmFormatter::new();
    let options = formatter.options_mut();
    options.set_hex_prefix("0x");
    options.set_hex_suffix("");
    options.set_small_hex_numbers_in_decimal(false);
    options.set_show_branch_size(false);
    options.set_rip_relative_addresses(false);
    options.set_branch_leading_zeros(false);
    options.set_masm_add_ds_prefix32(false);
    return formatter;
}

fn flow_of(instruction: &iced_x86::Instruction) -> Flow
{
    return match instruction.flow_control()
    {
        FlowControl::Next => Flow::Next,
        FlowControl::UnconditionalBranch | FlowControl::IndirectBranch => Flow::Jump,
        FlowControl::ConditionalBranch | FlowControl::XbeginXabortXend => Flow::Branch,
        FlowControl::Call | FlowControl::IndirectCall => Flow::Call,
        FlowControl::Return => Flow::Return,
        FlowControl::Interrupt | FlowControl::Exception => Flow::Stop,
    };
}

fn target_of(instruction: &iced_x86::Instruction) -> Option<u64>
{
    let is_near = matches!(instruction.op0_kind(), OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64);
    return is_near.then(|| return instruction.near_branch_target());
}

fn memory_of(instruction: &iced_x86::Instruction) -> Option<u64>
{
    let has_memory = (0..instruction.op_count()).any(|index| return instruction.op_kind(index) == OpKind::Memory);
    let is_fixed = instruction.memory_index() == Register::None && matches!(instruction.memory_base(), Register::None | Register::RIP);
    return (has_memory && is_fixed).then(|| return instruction.memory_displacement64());
}

fn number_of(instruction: &iced_x86::Instruction) -> Option<u64>
{
    return (0..instruction.op_count()).find_map(|index| return match instruction.op_kind(index)
    {
        OpKind::Immediate32 | OpKind::Immediate32to64 | OpKind::Immediate64 => Some(instruction.immediate(index)),
        _ => None,
    });
}

/// The instructions that `bytes`, which stand at `at`, are; no more than `most`. A byte that is none stands alone.
#[must_use]
pub fn instructions(bytes: &[u8], at: u64, width: Width, most: usize) -> Vec<Instruction>
{
    let mut decoder = Decoder::with_ip(width.bits(), bytes, at, DecoderOptions::NONE);
    let mut formatter = formatter();
    let mut found = Vec::new();
    while found.len() < most && decoder.can_decode()
    {
        let start = decoder.position();
        let instruction = decoder.decode();
        if instruction.is_invalid()
        {
            let Some(byte) = bytes.get(start) else
            {
                break;
            };
            found.push(Instruction {
                at: instruction.ip(),
                bytes: vec![*byte],
                text: format!("db 0x{byte:X}"),
                flow: Flow::Stop,
                target: None,
                memory: None,
                number: None,
                changeable: vec![false],
            });
            let next = start.saturating_add(1);
            if decoder.set_position(next).is_err()
            {
                break;
            }
            decoder.set_ip(instruction.ip().wrapping_add(1));
            continue;
        }
        let own = bytes.get(start..decoder.position()).unwrap_or_default().to_vec();
        let mut text = String::new();
        formatter.format(&instruction, &mut text);
        let offsets = decoder.get_constant_offsets(&instruction);
        let mut changeable = vec![false; own.len()];
        for (is_there, from, length) in [
            (offsets.has_displacement(), offsets.displacement_offset(), offsets.displacement_size()),
            (offsets.has_immediate(), offsets.immediate_offset(), offsets.immediate_size()),
        ]
        {
            // One byte is the place inside of a structure, or a small number, and stays.
            for byte in changeable.iter_mut().skip(from).take(if is_there && length >= 4 { length } else { 0 })
            {
                *byte = true;
            }
        }
        found.push(Instruction {
            at: instruction.ip(),
            bytes: own,
            text,
            flow: flow_of(&instruction),
            target: target_of(&instruction),
            memory: memory_of(&instruction),
            number: number_of(&instruction),
            changeable,
        });
    }
    return found;
}

/// A jump or a call that says itself where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leap
{
    pub at: u64,
    pub length: usize,
    pub leads_to: u64,
}

/// The jumps and calls in `bytes`, which stand at `at`, that go to a place `is_wanted` says yes to. This
/// writes no text, so it is fast enough for the whole code of a game.
#[must_use]
pub fn leaps(bytes: &[u8], at: u64, width: Width, is_wanted: &dyn Fn(u64) -> bool) -> Vec<Leap>
{
    let mut decoder = Decoder::with_ip(width.bits(), bytes, at, DecoderOptions::NONE);
    let mut instruction = iced_x86::Instruction::default();
    let mut found = Vec::new();
    while decoder.can_decode()
    {
        decoder.decode_out(&mut instruction);
        if let Some(leads_to) = target_of(&instruction).filter(|leads_to| return is_wanted(*leads_to))
        {
            found.push(Leap { at: instruction.ip(), length: instruction.len(), leads_to });
        }
    }
    return found;
}

/// The instructions in `bytes`, which stand at `at`, that name a place `is_wanted` says yes to: they go there, read
/// or write it, or have its address in them. As fast as [`leaps`].
#[must_use]
pub fn uses(bytes: &[u8], at: u64, width: Width, is_wanted: &dyn Fn(u64) -> bool) -> Vec<Leap>
{
    let mut decoder = Decoder::with_ip(width.bits(), bytes, at, DecoderOptions::NONE);
    let mut instruction = iced_x86::Instruction::default();
    let mut found = Vec::new();
    while decoder.can_decode()
    {
        decoder.decode_out(&mut instruction);
        let named = [target_of(&instruction), memory_of(&instruction).or_else(|| return based_memory_of(&instruction)), number_of(&instruction)];
        if let Some(leads_to) = named.into_iter().flatten().find(|named| return is_wanted(*named))
        {
            found.push(Leap { at: instruction.ip(), length: instruction.len(), leads_to });
        }
    }
    return found;
}

/// The place in `[eax*4+0x8A5B00]`, which is where a list begins.
fn based_memory_of(instruction: &iced_x86::Instruction) -> Option<u64>
{
    let has_memory = (0..instruction.op_count()).any(|index| return instruction.op_kind(index) == OpKind::Memory);
    return (has_memory && instruction.memory_displ_size() >= 4).then(|| return instruction.memory_displacement64());
}

/// Where the `count` instructions before the end of `before` begin. The length of an
/// instruction can only be read forwards, so this takes the row of instructions that most
/// beginnings lead to and that ends just there.
#[must_use]
pub fn starts_before(before: &[u8], end: u64, width: Width, count: usize) -> Vec<u64>
{
    let reach = before.len().min(count.saturating_mul(LONGEST).saturating_add(REACH_BACK));
    let mut best: Vec<u64> = Vec::new();
    let mut best_faults = usize::MAX;
    for back in (1..=reach).rev().take(LONGEST.saturating_add(1)).chain((1..=reach.min(LONGEST)).rev())
    {
        let bytes = before.get(before.len().saturating_sub(back)..).unwrap_or_default();
        let start = end.wrapping_sub(u64::try_from(back).unwrap_or(0));
        let row = instructions(bytes, start, width, usize::MAX);
        let ends_there = row.last().is_some_and(|last| return last.at.wrapping_add(u64::try_from(last.bytes.len()).unwrap_or(0)) == end);
        let faults = row.iter().rev().take(count).filter(|one| return one.text.starts_with("db ")).count();
        let starts: Vec<u64> = row.iter().map(|one| return one.at).collect();
        let is_long_enough = starts.len() >= count || best.len() < starts.len();
        if ends_there && is_long_enough && faults < best_faults
        {
            best_faults = faults;
            best = starts;
        }
    }
    return best.split_off(best.len().saturating_sub(count));
}

/// The bytes of `row` as a pattern that is likely to fit other versions of the program
/// too: `8B 0D ?? ?? ?? ?? 85 C9`.
#[must_use]
pub fn pattern_of(row: &[Instruction]) -> String
{
    let shown = |(byte, is_changeable): (&u8, &bool)| return if *is_changeable { "??".to_string() } else { format!("{byte:02X}") };
    let bytes = row.iter().flat_map(|one| return one.bytes.iter().zip(&one.changeable));
    return bytes.map(shown).collect::<Vec<_>>().join(" ");
}
