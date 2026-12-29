//! The types of the usual library that are one value and shown in a way of their own.

use super::moments;
use crate::machine::{Argument, Arguments, Kind, Label, Machine, NodeId, Shape, Stop, Texts, Value, same_text};
use crate::names::Name;
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::values::Endian;
use std::rc::Rc;

/// The longest number that is written in sevens of bits.
const MOST_LEB_BYTES: u64 = 19;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LibraryType
{
    /// Bytes that have to be there.
    Magic,
    /// How many bytes something has, in a number of this width or of a type that is given.
    Size(Option<u8>),
    Radix(u32),
    Guid,
    UnixTime(u8),
    DosDate,
    DosTime,
    FileTime,
    OleTime,
    Leb128 { is_signed: bool },
    Ipv4,
    Mac,
    Json,
}

impl LibraryType
{
    /// The number it is kept as, for a variable of the template.
    pub fn scalar(self) -> Option<Scalar>
    {
        return match self
        {
            Self::Size(Some(bytes)) => Some(Scalar::unsigned(bytes)),
            Self::UnixTime(bytes) => Some(if bytes == 8 { Scalar::signed(8) } else { Scalar::unsigned(4) }),
            Self::DosDate | Self::DosTime => Some(Scalar::unsigned(2)),
            Self::FileTime => Some(Scalar::unsigned(8)),
            Self::OleTime => Some(Scalar::Real { bytes: 8 }),
            _ => None,
        };
    }
}

/// `1.5 KiB`, as people speak of the size of a file.
fn shown_size(number: i128) -> String
{
    #[expect(clippy::cast_precision_loss, reason = "a size is shown with two digits after the point")]
    let mut size = number as f64;
    if size < 1024.0
    {
        return format!("{number} bytes");
    }
    let mut unit = "";
    for next in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"]
    {
        if size < 1024.0
        {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    return format!("{size:.2} {unit}");
}

/// Places one of these types. What is wrong with it is a fault of the file.
pub(crate) fn place_library_type(
    machine: &mut Machine<'_>,
    label: Label,
    type_name: Name,
    library: LibraryType,
    given: &Arguments<'_>,
    endian: Endian,
) -> Result<Option<NodeId>, Stop>
{
    let node = match library
    {
        LibraryType::Magic => magic(machine, label, type_name, given)?,
        LibraryType::Json => super::json::place(machine, label, type_name, given)?,
        LibraryType::Leb128 { is_signed } => leb128(machine, label, type_name, is_signed)?,
        LibraryType::Guid => {
            let (node, bytes) = bytes(machine, label, type_name, 16)?;
            show(machine, node, &moments::guid(&bytes, endian == Endian::Big));
            node
        }
        LibraryType::Ipv4 => {
            let (node, bytes) = bytes(machine, label, type_name, 4)?;
            show(machine, node, &bytes.iter().map(u8::to_string).collect::<Vec<String>>().join("."));
            node
        }
        LibraryType::Mac => {
            let (node, bytes) = bytes(machine, label, type_name, 6)?;
            show(machine, node, &bytes.iter().map(|byte| return format!("{byte:02X}")).collect::<Vec<String>>().join(":"));
            node
        }
        LibraryType::Size(None) | LibraryType::Radix(_) => {
            let Some(Argument::Type(concrete)) = given.as_ref().and_then(|given| return given.first()) else
            {
                return Err(machine.fault("this type has to be given the type of a number"));
            };
            let Kind::Plain(scalar) = concrete.kind else
            {
                return Err(machine.fault("this type has to be given the type of a number"));
            };
            let node = machine.place_plain(label, type_name, scalar, concrete.endian.unwrap_or(endian))?;
            match library
            {
                LibraryType::Radix(radix) => machine.show_in_radix(node, radix)?,
                _ => show_number(machine, node, shown_size)?,
            }
            node
        }
        _ => {
            let scalar = library.scalar().unwrap_or(Scalar::unsigned(4));
            let node = machine.place_plain(label, type_name, scalar, endian)?;
            match library
            {
                LibraryType::Size(_) => show_number(machine, node, shown_size)?,
                LibraryType::UnixTime(_) => show_number(machine, node, moments::unix_time)?,
                LibraryType::DosDate => show_number(machine, node, moments::dos_date)?,
                LibraryType::DosTime => show_number(machine, node, moments::dos_time)?,
                LibraryType::FileTime => show_number(machine, node, moments::file_time)?,
                _ => {
                    let days = machine.plain(Value::Field(node))?.real().unwrap_or_default();
                    show(machine, node, &moments::ole_time(days));
                }
            }
            node
        }
    };
    return Ok(Some(node));
}

fn show(machine: &mut Machine<'_>, node: NodeId, text: &str)
{
    machine.nodes.extra(node).shown = Some(Rc::from(text));
}

fn show_number(machine: &mut Machine<'_>, node: NodeId, shown: fn(i128) -> String) -> Result<(), Stop>
{
    let number = machine.plain(Value::Field(node))?.whole().unwrap_or_default();
    show(machine, node, &shown(number));
    return Ok(());
}

/// A field of so many bytes, and the bytes.
fn bytes(machine: &mut Machine<'_>, label: Label, type_name: Name, length: u64) -> Result<(NodeId, Vec<u8>), Stop>
{
    let at = machine.take_room(length)?;
    let node = machine.add_node(label, type_name, at, length, Shape::Bytes)?;
    let length = usize::try_from(length).unwrap_or_default();
    let read = if machine.is_detached() { vec![0; length] } else { machine.bytes_at(at, length).unwrap_or_default() };
    if machine.is_detached()
    {
        machine.nodes.extra(node).value = Some(Value::text(&read));
    }
    return Ok((node, read));
}

fn magic(machine: &mut Machine<'_>, label: Label, type_name: Name, given: &Arguments<'_>) -> Result<NodeId, Stop>
{
    let Some(Argument::Value(Value::Text(expected))) = given.as_ref().and_then(|given| return given.first()) else
    {
        return Err(machine.fault("this type has to be given the text that is expected"));
    };
    let length = u64::try_from(expected.len()).unwrap_or(u64::MAX);
    let at = machine.take_room(length)?;
    let kind = sa_mod_manager_byte_editing::values::TextKind::Latin;
    let node = machine.add_node(label, type_name, at, length, Shape::Text { kind, bytes: 1, is_ended: true })?;
    if machine.is_detached()
    {
        machine.nodes.extra(node).value = Some(Value::Text(Rc::clone(expected)));
        return Ok(node);
    }
    let found = machine.bytes_at(at, expected.len()).unwrap_or_default();
    if !same_text(&found, expected, Texts::WithoutEnd)
    {
        let [expected, found] = [expected.as_slice(), &found].map(|text| return text.escape_ascii().to_string());
        return Err(machine.fault(format!("\"{expected}\" is expected at {:#X}, but the file has \"{found}\" there", machine.address(at))));
    }
    return Ok(node);
}

/// A number in sevens of bits, of which the last has its highest bit clear.
fn leb128(machine: &mut Machine<'_>, label: Label, type_name: Name, is_signed: bool) -> Result<NodeId, Stop>
{
    let start = machine.position;
    let mut length = 0_u64;
    let mut number = 0_i128;
    let mut shift = 0_u32;
    loop
    {
        let at = start.saturating_add(length);
        let byte = if machine.is_detached() { Some(0) } else { machine.scalar_at(at, Scalar::unsigned(1), Endian::Little).and_then(|value| return value.whole()) };
        let Some(byte) = byte.filter(|_| return length < MOST_LEB_BYTES) else
        {
            return Err(machine.fault(format!("the number at {:#X} never ends", machine.address(start))));
        };
        number |= (byte & 0x7F).checked_shl(shift).unwrap_or_default();
        shift = shift.saturating_add(7);
        length = length.saturating_add(1);
        if byte & 0x80 == 0
        {
            if is_signed && byte & 0x40 != 0
            {
                number |= (-1_i128).checked_shl(shift).unwrap_or_default();
            }
            break;
        }
    }
    let at = machine.take_room(length)?;
    let node = machine.add_node(label, type_name, at, length, Shape::Bytes)?;
    machine.nodes.extra(node).value = Some(Value::Whole(number));
    return Ok(node);
}
