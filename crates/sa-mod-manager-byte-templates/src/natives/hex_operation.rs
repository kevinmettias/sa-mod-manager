//! `HexOperation(operation, start, size, operand, step, skip)`: one calculation over a stretch of the file,
//! number by number. How wide the numbers are is what the operand is, `(ushort)5`.

use super::Table;
use crate::machine::{Machine, Stop, Value, decode, encode, turned};
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::values::Endian;

pub(super) const WRITERS: Table = &[("HexOperation", hex_operation)];

const PREFIX: &str = "HEXOP_";
const OPERATIONS: [&str; 20] = [
    "ASSIGN", "ADD", "SUBTRACT", "MULTIPLY", "DIVIDE", "NEGATE", "MODULUS", "SET_MINIMUM", "SET_MAXIMUM", "SWAP_BYTES", "BINARY_AND", "BINARY_OR",
    "BINARY_XOR", "BINARY_INVERT", "SHIFT_LEFT", "SHIFT_RIGHT", "SHIFT_BLOCK_LEFT", "SHIFT_BLOCK_RIGHT", "ROTATE_LEFT", "ROTATE_RIGHT",
];

pub(super) fn constant(name: &str) -> Option<i128>
{
    let name = name.strip_prefix(PREFIX)?;
    return OPERATIONS.iter().position(|own| return *own == name).and_then(|index| return i128::try_from(index).ok());
}

fn of_reals(operation: &str, own: f64, operand: f64) -> Option<f64>
{
    // dispatch-table: allow: the calculations of the language
    return Some(match operation
    {
        "ASSIGN" => operand,
        "ADD" => own + operand,
        "SUBTRACT" => own - operand,
        "MULTIPLY" => own * operand,
        "DIVIDE" if operand != 0.0 => own / operand,
        "MODULUS" if operand != 0.0 => own % operand,
        "NEGATE" => -own,
        "SET_MINIMUM" => own.max(operand),
        "SET_MAXIMUM" => own.min(operand),
        _ => return None,
    });
}

/// The bits of `own` in a circle of `bits`, `by` places to the left.
fn turned_left(own: i128, by: i128, bits: u32) -> i128
{
    let mask = 1_i128.checked_shl(bits).unwrap_or(0).wrapping_sub(1);
    let by = u32::try_from(by.rem_euclid(i128::from(bits.max(1)))).unwrap_or_default();
    let own = own & mask;
    return (own.checked_shl(by).unwrap_or(0) | own.checked_shr(bits.saturating_sub(by)).unwrap_or(0)) & mask;
}

fn of_wholes(operation: &str, own: i128, operand: i128, bits: u32) -> Option<i128>
{
    let places = u32::try_from(operand).ok();
    // dispatch-table: allow: the calculations of the language
    return match operation
    {
        "ASSIGN" => Some(operand),
        "ADD" => Some(own.wrapping_add(operand)),
        "SUBTRACT" => Some(own.wrapping_sub(operand)),
        "MULTIPLY" => Some(own.wrapping_mul(operand)),
        "DIVIDE" => own.checked_div(operand),
        "MODULUS" => own.checked_rem(operand),
        "NEGATE" => Some(own.wrapping_neg()),
        "SET_MINIMUM" => Some(own.max(operand)),
        "SET_MAXIMUM" => Some(own.min(operand)),
        "BINARY_AND" => Some(own & operand),
        "BINARY_OR" => Some(own | operand),
        "BINARY_XOR" => Some(own ^ operand),
        "BINARY_INVERT" => Some(!own),
        "SHIFT_LEFT" => places.map(|places| return own.checked_shl(places).unwrap_or(0)),
        "SHIFT_RIGHT" => places.map(|places| return own.checked_shr(places).unwrap_or(if own < 0 { -1 } else { 0 })),
        "ROTATE_LEFT" => Some(turned_left(own, operand, bits)),
        "ROTATE_RIGHT" => Some(turned_left(own, operand.wrapping_neg(), bits)),
        _ => None,
    };
}

fn calculated(operation: &str, own: &Value, operand: &Value, scalar: Scalar) -> Option<Value>
{
    if operation == "SWAP_BYTES"
    {
        return Some(turned(own, scalar));
    }
    if matches!(scalar, Scalar::Real { .. })
    {
        return of_reals(operation, own.real()?, operand.real()?).map(Value::Real);
    }
    let bits = u32::try_from(scalar.length()).ok()?.checked_mul(8)?;
    return of_wholes(operation, own.whole()?, operand.whole()?, bits).map(Value::Whole);
}

/// Shifts a whole stretch of numbers as if it were one, the first number being the highest part of it.
fn shifted_as_a_block(bytes: &[u8], operation: &str, by: i128, scalar: Scalar, endian: Endian) -> Option<Vec<u8>>
{
    let width = usize::try_from(scalar.length()).ok()?;
    let bits = u32::try_from(width).ok()?.checked_mul(8)?;
    let by = u32::try_from(by).ok().filter(|by| return *by <= bits)?;
    let mask = 1_i128.checked_shl(bits)?.wrapping_sub(1);
    let numbers: Vec<i128> = bytes.chunks_exact(width).map(|own| return decode(own, scalar, endian).whole().unwrap_or_default() & mask).collect();
    let is_left = operation == "SHIFT_BLOCK_LEFT";
    let at = |index: Option<usize>| return index.and_then(|index| return numbers.get(index)).copied().unwrap_or(0);
    let mut made = Vec::with_capacity(bytes.len());
    for (index, own) in numbers.iter().enumerate()
    {
        let rest = bits.saturating_sub(by);
        let number = if is_left { (own << by) | (at(index.checked_add(1)) >> rest) } else { (own >> by) | (at(index.checked_sub(1)) << rest) };
        made.extend(encode(&Value::Whole(number & mask), scalar, endian));
    }
    made.extend_from_slice(bytes.chunks_exact(width).remainder());
    return Some(made);
}

/// Says how many bytes were changed.
fn hex_operation(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    let operation = usize::try_from(number).ok().and_then(|number| return OPERATIONS.get(number)).copied();
    let operation = operation.ok_or_else(|| return machine.fault(format!("there is no operation {number}")))?;
    let start = machine.given_place(given, 1)?;
    let left = machine.end().saturating_sub(start);
    let size = u64::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    let size = if size == 0 { left } else { size.min(left) };
    let mut operand = machine.given(given, 3)?;
    let usual = if matches!(operand, Value::Real(_)) { Scalar::Real { bytes: 8 } } else { Scalar::signed(4) };
    // A `char` is a number here, and one with a sign.
    let scalar = match machine.given_scalar(given, 3)
    {
        Some(Scalar::Character { bytes: 1 }) => Scalar::signed(1),
        given => given.unwrap_or(usual),
    };
    let step = if given.len() > 4 { machine.given(given, 4)? } else { Value::Whole(0) };
    let skip = usize::try_from(machine.given_whole_or(given, 5, 0)?).unwrap_or_default();
    if !machine.may_change()
    {
        return Ok(Value::Whole(0));
    }
    let width = usize::try_from(scalar.length()).unwrap_or(1).max(1);
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    machine.pay_for(size)?;
    let mut bytes = machine.reader.bytes(start, size).ok_or_else(|| return machine.fault("this part of the file cannot be read"))?;
    let endian = machine.endian;
    if operation.starts_with("SHIFT_BLOCK")
    {
        let made = shifted_as_a_block(&bytes, operation, operand.whole().unwrap_or(-1), scalar, endian);
        let made = made.ok_or_else(|| return machine.fault(format!("{PREFIX}{operation} cannot shift by this number")))?;
        machine.take_steps(u64::try_from(bytes.len()).unwrap_or(u64::MAX))?;
        machine.put(start, &made)?;
        return Ok(Value::of_length(u64::try_from(made.len()).unwrap_or(u64::MAX)));
    }
    let (mut at, mut changed) = (0_usize, 0_u64);
    while let Some(own) = bytes.get_mut(at..at.saturating_add(width))
    {
        machine.take_steps(1)?;
        let made = calculated(operation, &decode(own, scalar, endian), &operand, scalar);
        let made = made.ok_or_else(|| return machine.fault(format!("{PREFIX}{operation} cannot be done with this number")))?;
        own.copy_from_slice(&encode(&made, scalar, endian));
        changed = changed.saturating_add(scalar.length());
        at = at.saturating_add(width).saturating_add(skip);
        operand = match (&operand, &step)
        {
            (Value::Real(operand), step) => Value::Real(operand + step.real().unwrap_or_default()),
            (operand, step) => Value::Whole(operand.whole().unwrap_or_default().wrapping_add(step.whole().unwrap_or_default())),
        };
    }
    machine.put(start, &bytes)?;
    return Ok(Value::of_length(changed));
}
