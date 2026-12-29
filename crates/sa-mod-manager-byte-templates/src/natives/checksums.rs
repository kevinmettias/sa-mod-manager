//! Sums and remainders over the bytes of a file or of a field, in the pattern language.

use super::Table;
use super::core::{endian_of, scalar_of};
use crate::machine::{Machine, Stop, Value};

pub(super) const PATTERNS: Table = &[
    ("std::hash::crc8", |machine, given| return cyclic(machine, given, 8)),
    ("std::hash::crc16", |machine, given| return cyclic(machine, given, 16)),
    ("std::hash::crc32", |machine, given| return cyclic(machine, given, 32)),
    ("std::hash::crc64", |machine, given| return cyclic(machine, given, 64)),
    ("std::math::accumulate", accumulate),
];

/// What a cyclic checksum is made of.
#[derive(Clone, Copy, Debug)]
pub(super) struct Remainder
{
    pub width: u32,
    pub start: u64,
    pub polynomial: u64,
    pub at_end: u64,
    pub is_input_turned: bool,
    pub is_output_turned: bool,
}

pub(super) fn remainder(bytes: &[u8], setup: Remainder) -> u64
{
    let most = u64::MAX >> 64_u32.saturating_sub(setup.width);
    let highest = 1_u64 << setup.width.saturating_sub(1);
    let mut rest = setup.start;
    for byte in bytes
    {
        let byte = if setup.is_input_turned { byte.reverse_bits() } else { *byte };
        rest ^= u64::from(byte) << setup.width.saturating_sub(8);
        for _ in 0..8
        {
            let is_over = rest & highest != 0;
            rest = (rest << 1) & most;
            if is_over
            {
                rest ^= setup.polynomial;
            }
        }
    }
    if setup.is_output_turned
    {
        rest = rest.reverse_bits() >> 64_u32.saturating_sub(setup.width);
    }
    return rest ^ setup.at_end;
}

/// `crc32(bytes, start, polynomial, xor_at_end, is_input_turned, is_output_turned)`
fn cyclic(machine: &mut Machine<'_>, given: &[Value], width: u32) -> Result<Value, Stop>
{
    let of = given.first().cloned().unwrap_or(Value::Nothing);
    let bytes = machine.raw_bytes(&of)?;
    machine.pay_for(bytes.len().saturating_mul(8))?;
    let most = u64::MAX >> 64_u32.saturating_sub(width);
    let mut numbers = [0_u64; 3];
    for (index, number) in numbers.iter_mut().enumerate()
    {
        let own = machine.given_whole(given, index.saturating_add(1))?;
        *number = u64::try_from(own & i128::from(most)).unwrap_or_default();
    }
    let [start, polynomial, at_end] = numbers;
    let is_input_turned = machine.given_whole_or(given, 4, 0)? != 0;
    let is_output_turned = machine.given_whole_or(given, 5, 0)? != 0;
    return Ok(Value::Whole(i128::from(remainder(&bytes, Remainder { width, start, polynomial, at_end, is_input_turned, is_output_turned }))));
}

/// `accumulate(from, to, size, section, operation, order)`: the numbers from one address to
/// another added up, or multiplied, or the least or the greatest of them.
fn accumulate(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [from, to] = [machine.given_place(given, 0)?, machine.given_place(given, 1)?];
    let bytes = machine.given_whole_or(given, 2, 1)?;
    let scalar = scalar_of(machine, bytes, false)?;
    let operation = machine.given_whole_or(given, 4, 0)?;
    let order = machine.given_whole_or(given, 5, 0)?;
    let endian = endian_of(machine, order)?;
    let to = to.min(machine.end());
    let mut all: Option<i128> = None;
    let mut at = from;
    while at.saturating_add(scalar.length()) <= to && !machine.is_detached()
    {
        machine.take_steps(1)?;
        let own = machine.reader.scalar(at, scalar, endian).and_then(|value| return value.whole()).unwrap_or_default();
        all = Some(match (all, operation)
        {
            (None, _) => own,
            (Some(all), 1) => all.wrapping_mul(own),
            (Some(all), 3) => all.min(own),
            (Some(all), 4) => all.max(own),
            (Some(all), _) => all.wrapping_add(own),
        });
        at = at.saturating_add(scalar.length());
    }
    return Ok(Value::Whole(all.unwrap_or_default()));
}
