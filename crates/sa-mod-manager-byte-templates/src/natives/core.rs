//! What a pattern asks about itself: its fields, their attributes, the order of bytes.

use super::Table;
use super::given::nothing;
use crate::machine::{Machine, NodeId, Stop, Value};
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::values::Endian;
use std::rc::Rc;

pub(super) const PATTERNS: Table = &[
    ("std::core::array_index", array_index),
    ("std::core::member_count", member_count),
    ("std::core::has_member", has_member),
    ("std::core::set_endian", set_endian),
    ("std::core::get_endian", get_endian),
    ("std::core::formatted_value", formatted_value),
    ("std::core::is_valid_enum", is_valid_enum),
    ("std::core::set_pattern_color", set_color),
    ("std::core::set_display_name", set_name),
    ("std::core::set_pattern_comment", set_comment),
    ("std::core::has_attribute", has_attribute),
    ("std::core::get_attribute_value", attribute_value),
    ("std::core::get_attribute_argument", attribute_value),
    ("std::core::insert_pattern", nothing),
    ("std::core::set_pattern_palette_colors", nothing),
    ("std::core::reset_pattern_palette", nothing),
    ("std::sizeof_pack", count_of_rest),
    ("std::sys::sizeof_pack", count_of_rest),
    ("std::env", env),
    ("std::sys::env", env),
    ("std::ptr::relative_to_pointer", relative_to_pointer),
    ("std::ptr::relative_to_end", relative_to_end),
    ("std::ptr::relative_to_parent", relative_to_parent),
];

/// What the usual library calls the orders of bytes. The first is that of the computer,
/// whatever the file has.
pub(super) fn endian_of(machine: &Machine<'_>, number: i128) -> Result<Endian, Stop>
{
    return match number
    {
        0 | 2 => Ok(Endian::Little),
        1 => Ok(Endian::Big),
        _ => Err(machine.fault(format!("{number} is no order of bytes"))),
    };
}

fn field(machine: &mut Machine<'_>, given: &[Value]) -> Result<NodeId, Stop>
{
    let Some(Value::Field(node)) = given.first().map(|value| return machine.value_behind(value)) else
    {
        return Err(machine.fault("this function has to be given a field"));
    };
    return Ok(node);
}

fn array_index(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::of_length(machine.indices.last().copied().unwrap_or_default()));
}

fn member_count(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Some(Value::Field(node)) = given.first().map(|value| return machine.value_behind(value)) else
    {
        return Ok(Value::Whole(match machine.given(given, 0)?
        {
            Value::Row(row) => i128::try_from(row.len()).unwrap_or_default(),
            Value::Text(text) => i128::try_from(text.len()).unwrap_or_default(),
            _ => 0,
        }));
    };
    return Ok(Value::of_length(machine.nodes.entries_of(node)));
}

fn has_member(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let name = machine.given_text(given, 1)?;
    let name = machine.program.names.find(&String::from_utf8_lossy(&name));
    return Ok(Value::Flag(name.is_some_and(|name| return machine.has_member(node, name))));
}

fn set_endian(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    machine.endian = endian_of(machine, number)?;
    machine.view.endian = machine.endian;
    return Ok(Value::Nothing);
}

fn get_endian(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Whole(if machine.view.endian == Endian::Big { 1 } else { 2 }));
}

fn formatted_value(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let shown = given.first().map(|value| return machine.shown_plainly(value));
    return machine.made(shown.unwrap_or_default());
}

fn is_valid_enum(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Value::Entry(id, number) = machine.given(given, 0)? else
    {
        return Ok(Value::Flag(false));
    };
    let table = machine.enumeration(crate::syntax::TypeId(id))?;
    return Ok(Value::Flag(table.name_of(number).is_some()));
}

fn set_color(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let number = machine.given_whole(given, 1)?;
    machine.nodes.get_mut(node).color = crate::machine::color_of_number(number & 0x00FF_FFFF);
    return Ok(Value::Nothing);
}

fn set_name(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let name = machine.given_text(given, 1)?;
    machine.pay_for(name.len())?;
    machine.nodes.extra(node).name = Some(Rc::from(String::from_utf8_lossy(&name)));
    return Ok(Value::Nothing);
}

fn set_comment(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let comment = machine.given_text(given, 1)?;
    machine.pay_for(comment.len())?;
    machine.nodes.extra(node).comment = Some(Rc::from(String::from_utf8_lossy(&comment)));
    return Ok(Value::Nothing);
}

fn has_attribute(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let name = machine.given_text(given, 1)?;
    let is_there = machine.attribute_of(node, &String::from_utf8_lossy(&name)).is_some();
    return Ok(Value::Flag(is_there));
}

fn attribute_value(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let node = field(machine, given)?;
    let name = machine.given_text(given, 1)?;
    let index = machine.given_whole_or(given, 2, 0)?;
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    return machine.argument_of_attribute(node, &String::from_utf8_lossy(&name), index);
}

fn count_of_rest(_machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    // What was left over arrives here as single values already.
    return Ok(Value::of_length(u64::try_from(given.len()).unwrap_or(u64::MAX)));
}

/// No template learns anything about the computer it runs on.
fn env(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::text(""));
}

fn relative_to_pointer(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.nodes.get(machine.this()).at;
    return Ok(Value::Whole(machine.address(at)));
}

fn relative_to_parent(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let parent = machine.parent_of(machine.this());
    return Ok(Value::Whole(machine.address(machine.nodes.get(parent).at)));
}

fn relative_to_end(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Whole(machine.address(machine.end())));
}

/// The plain type of `bytes` bytes, for functions that are told how many to read.
pub(super) fn scalar_of(machine: &Machine<'_>, bytes: i128, is_signed: bool) -> Result<Scalar, Stop>
{
    let bytes = u8::try_from(bytes).ok().filter(|bytes| return (1..=16).contains(bytes));
    let bytes = bytes.ok_or_else(|| return machine.fault("a number has from 1 to 16 bytes"))?;
    return Ok(Scalar::Whole { bytes, is_signed });
}
