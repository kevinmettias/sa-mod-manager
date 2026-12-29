//! What a pattern does with sections, the bytes that it makes for itself.

use super::Table;
use super::given::nothing;
use crate::machine::{Machine, Stop, Value};

pub(super) const PATTERNS: Table = &[
    ("std::mem::create_section", create),
    ("std::mem::delete_section", nothing),
    ("std::mem::set_section_size", set_size),
    ("std::mem::get_section_size", size),
    ("std::mem::copy_section_to_section", copy_section),
    ("std::mem::copy_value_to_section", copy_value),
    ("hex::dec::zlib_decompress", unpack),
    ("hex::dec::bzip_decompress", unpack),
    ("hex::dec::lzma_decompress", unpack),
    ("hex::dec::zstd_decompress", unpack),
    ("hex::dec::lz4_decompress", unpack),
    ("hex::dec::lzf_decompress", unpack),
    ("hex::dec::lznt1_decompress", unpack),
];

/// Says that nothing came of it, which patterns are prepared for.
fn unpack(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.warn_once("the template unpacks something, which is left packed here");
    return Ok(Value::Flag(false));
}

fn number_of(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<usize, Stop>
{
    let number = machine.given_whole(given, index)?;
    return usize::try_from(number).map_err(|_| return machine.fault(format!("there is no section {number}")));
}

fn place_of(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<u64, Stop>
{
    let place = machine.given_whole(given, index)?;
    return u64::try_from(place).map_err(|_| return machine.fault(format!("{place} is no place in a section")));
}

fn create(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.new_section()?;
    return Ok(Value::of_length(u64::try_from(number).unwrap_or(u64::MAX)));
}

fn set_size(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = number_of(machine, given, 0)?;
    let size = place_of(machine, given, 1)?;
    machine.resize_section(number, size)?;
    return Ok(Value::Nothing);
}

fn size(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = number_of(machine, given, 0)?;
    return Ok(Value::of_length(if number == 0 { machine.size() } else { machine.size_of_section(number) }));
}

/// `copy_section_to_section(from, from_address, to, to_address, size)`
fn copy_section(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let from = number_of(machine, given, 0)?;
    let at = if from == 0 { machine.given_place(given, 1)? } else { place_of(machine, given, 1)? };
    let to = number_of(machine, given, 2)?;
    let [to_place, length] = [place_of(machine, given, 3)?, place_of(machine, given, 4)?];
    let bytes = machine.bytes_of_section(from, at, length)?;
    machine.write_to_section(to, to_place, &bytes)?;
    return Ok(Value::Nothing);
}

/// `copy_value_to_section(value, section, address)`
fn copy_value(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Some(value) = given.first() else
    {
        return Err(machine.fault("this function has to be given something to copy"));
    };
    let bytes = machine.raw_bytes(value)?;
    let to = number_of(machine, given, 1)?;
    let at = place_of(machine, given, 2)?;
    machine.write_to_section(to, at, &bytes)?;
    return Ok(Value::Nothing);
}
