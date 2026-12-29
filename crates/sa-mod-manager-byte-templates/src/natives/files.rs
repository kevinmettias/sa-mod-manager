//! Going through the file and reading from it, for the templates of the 010 Editor.

use super::Table;
use super::texts::write_at;
use crate::machine::{Machine, Stop, Value};
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::digest::{DigestKind, digests};
use sa_mod_manager_byte_editing::search::{BytePattern, Query, find_next, find_previous};
use sa_mod_manager_byte_editing::values::{Endian, TextKind};

pub(super) const TEMPLATES: Table = &[
    ("FTell", tell),
    ("FSeek", seek),
    ("FSkip", skip),
    ("FEof", eof),
    ("FileSize", file_size),
    ("ReadByte", |machine, given| return read(machine, given, Scalar::signed(1))),
    ("ReadUByte", |machine, given| return read(machine, given, Scalar::unsigned(1))),
    ("ReadShort", |machine, given| return read(machine, given, Scalar::signed(2))),
    ("ReadUShort", |machine, given| return read(machine, given, Scalar::unsigned(2))),
    ("ReadInt", |machine, given| return read(machine, given, Scalar::signed(4))),
    ("ReadUInt", |machine, given| return read(machine, given, Scalar::unsigned(4))),
    ("ReadInt64", |machine, given| return read(machine, given, Scalar::signed(8))),
    ("ReadQuad", |machine, given| return read(machine, given, Scalar::signed(8))),
    ("ReadUInt64", |machine, given| return read(machine, given, Scalar::unsigned(8))),
    ("ReadUQuad", |machine, given| return read(machine, given, Scalar::unsigned(8))),
    ("ReadHFloat", |machine, given| return read(machine, given, Scalar::Real { bytes: 2 })),
    ("ReadFloat", |machine, given| return read(machine, given, Scalar::Real { bytes: 4 })),
    ("ReadDouble", |machine, given| return read(machine, given, Scalar::Real { bytes: 8 })),
    ("ReadString", read_string),
    ("ReadWString", read_wide_string),
    ("ReadStringLength", string_length),
    ("ReadWStringLength", wide_string_length),
    ("ReadLine", read_line),
    ("FindFirst", find_first),
    ("Checksum", checksum),
    ("BigEndian", |machine, _| return set_order(machine, Endian::Big)),
    ("LittleEndian", |machine, _| return set_order(machine, Endian::Little)),
    ("IsBigEndian", |machine, _| return Ok(Value::Flag(machine.endian == Endian::Big))),
    ("IsLittleEndian", |machine, _| return Ok(Value::Flag(machine.endian == Endian::Little))),
    ("BitfieldRightToLeft", |machine, _| return set_bits_from_low(machine, true)),
    ("BitfieldLeftToRight", |machine, _| return set_bits_from_low(machine, false)),
    ("BitfieldEnablePadding", |machine, _| return set_bit_padding(machine, true)),
    ("BitfieldDisablePadding", |machine, _| return set_bit_padding(machine, false)),
    ("WriteByte", left_out),
    ("WriteUByte", left_out),
    ("WriteShort", left_out),
    ("WriteUShort", left_out),
    ("WriteInt", left_out),
    ("WriteUInt", left_out),
    ("WriteInt64", left_out),
    ("WriteUInt64", left_out),
    ("WriteFloat", left_out),
    ("WriteDouble", left_out),
    ("WriteString", left_out),
    ("WriteWString", left_out),
    ("WriteBytes", left_out),
    ("InsertBytes", left_out),
    ("OverwriteBytes", left_out),
    ("DeleteBytes", left_out),
    ("FileSave", left_out),
];

pub(super) const WRITERS: Table = &[("ReadBytes", read_bytes)];

/// The digests by the numbers that templates know them by, from 0 on.
const CHECKSUMS: [&str; 20] = [
    "CHECKSUM_BYTE",
    "CHECKSUM_SHORT_LE",
    "CHECKSUM_SHORT_BE",
    "CHECKSUM_INT_LE",
    "CHECKSUM_INT_BE",
    "CHECKSUM_INT64_LE",
    "CHECKSUM_INT64_BE",
    "CHECKSUM_SUM8",
    "CHECKSUM_SUM16",
    "CHECKSUM_SUM32",
    "CHECKSUM_SUM64",
    "CHECKSUM_CRC16",
    "CHECKSUM_CRCCCITT",
    "CHECKSUM_CRC32",
    "CHECKSUM_ADLER32",
    "CHECKSUM_MD2",
    "CHECKSUM_MD4",
    "CHECKSUM_MD5",
    "CHECKSUM_SHA1",
    "CHECKSUM_SHA256",
];

/// The number of a checksum by its name.
pub(super) fn constant(name: &str) -> Option<i128>
{
    let index = CHECKSUMS.iter().position(|own| return *own == name)?;
    return i128::try_from(index).ok();
}

fn tell(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Whole(machine.address(machine.position)));
}

/// Goes to a place, or stays and says -1 when that is outside of the file.
fn go_to(machine: &mut Machine<'_>, address: i128) -> Value
{
    let Some(at) = machine.place_at(address).ok().filter(|at| return *at <= machine.end()) else
    {
        return Value::Whole(-1);
    };
    machine.position = at;
    return Value::Whole(0);
}

fn seek(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let address = machine.given_whole(given, 0)?;
    return Ok(go_to(machine, address));
}

fn skip(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let distance = machine.given_whole(given, 0)?;
    let address = machine.address(machine.position).saturating_add(distance);
    return Ok(go_to(machine, address));
}

fn eof(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Flag(machine.position >= machine.end()));
}

fn file_size(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::of_length(machine.end()));
}

fn read(machine: &mut Machine<'_>, given: &[Value], scalar: Scalar) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    if machine.is_detached()
    {
        return Ok(Value::Whole(0));
    }
    let value = machine.reader.scalar(at, scalar, machine.endian);
    return value.ok_or_else(|| return machine.fault(format!("{} bytes cannot be read at {:#X}", scalar.length(), machine.address(at))));
}

/// How long the text at the first value is, with its zero, but no longer than the second.
fn length_of_text(machine: &mut Machine<'_>, given: &[Value], width: u8) -> Result<(u64, u64), Stop>
{
    let at = machine.given_place(given, 0)?;
    let most = u64::try_from(machine.given_whole_or(given, 1, -1)?).ok().map(|most| return most.saturating_mul(u64::from(width)));
    let left = machine.end().saturating_sub(at);
    if machine.is_detached()
    {
        return Ok((at, 0));
    }
    // A text that nothing ends goes to the end of the file.
    let length = match machine.length_to_zero(at, width)
    {
        Ok(length) => length,
        Err(Stop::Fault(_)) => left,
        Err(stop) => return Err(stop),
    };
    return Ok((at, length.min(most.unwrap_or(u64::MAX)).min(left)));
}

fn text_at(machine: &mut Machine<'_>, at: u64, length: u64) -> Result<Vec<u8>, Stop>
{
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    machine.pay_for(length)?;
    return Ok(machine.reader.bytes(at, length).unwrap_or_default());
}

fn read_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (at, length) = length_of_text(machine, given, 1)?;
    let mut text = text_at(machine, at, length)?;
    text.retain(|byte| return *byte != 0);
    return Ok(Value::text(text));
}

fn read_wide_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (at, length) = length_of_text(machine, given, 2)?;
    let text = text_at(machine, at, length)?;
    let kind = if machine.endian == Endian::Big { TextKind::Utf16Big } else { TextKind::Utf16 };
    return Ok(Value::text(kind.decode(&text)));
}

fn string_length(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return length_of_text(machine, given, 1).map(|(_, length)| return Value::of_length(length));
}

fn wide_string_length(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return length_of_text(machine, given, 2).map(|(_, length)| return Value::of_length(length / 2));
}

/// The rest of the line at a place, with its end unless the third value says no.
fn read_line(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let most = u64::try_from(machine.given_whole_or(given, 1, -1)?).unwrap_or(1 << 16).min(1 << 16);
    let keeps_end = machine.given_whole_or(given, 2, 1)? != 0;
    let text = text_at(machine, at, most.min(machine.end().saturating_sub(at)))?;
    let end = text.iter().position(|byte| return *byte == b'\n').map_or(text.len(), |index| return index.saturating_add(1));
    let line = text.get(..end).unwrap_or_default();
    let without_end = line.strip_suffix(b"\n").map_or(line, |line| return line.strip_suffix(b"\r").unwrap_or(line));
    return machine.made(if keeps_end { line } else { without_end });
}

/// `ReadBytes(into, at, count)`
fn read_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 1)?;
    let count = machine.given_whole(given, 2)?;
    let count = usize::try_from(count).map_err(|_| return machine.fault(format!("{count} bytes cannot be read")))?;
    machine.pay_for(count)?;
    let bytes = if machine.is_detached() { Some(vec![0; count]) } else { machine.reader.bytes(at, count) };
    let bytes = bytes.ok_or_else(|| return machine.fault(format!("{count} bytes cannot be read at {:#X}", machine.address(at))))?;
    return write_at(machine, given, 0, &bytes);
}

/// `FindFirst(what, matches_case, whole_word, method, tolerance, forward, start, size)`
fn find_first(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let wanted = machine.given(given, 0)?;
    let bytes = match &wanted
    {
        Value::Text(_) => machine.given_text(given, 0)?,
        // A number is looked for as an `int`, in the order of now.
        other => {
            let whole = other.whole().unwrap_or_default();
            let four = Scalar::unsigned(4).wrap(whole);
            let four = u32::try_from(four).unwrap_or_default();
            if machine.endian == Endian::Big { four.to_be_bytes().to_vec() } else { four.to_le_bytes().to_vec() }
        }
    };
    if bytes.is_empty()
    {
        return Ok(Value::Whole(-1));
    }
    let matches_case = machine.given_whole_or(given, 1, 1)? != 0;
    let goes_forward = machine.given_whole_or(given, 5, 1)? != 0;
    let start = if given.len() > 6 { machine.given_place(given, 6)? } else { 0 };
    let size = u64::try_from(machine.given_whole_or(given, 7, 0)?).unwrap_or_default();
    let end = if size == 0 { machine.end() } else { start.saturating_add(size).min(machine.end()) };
    machine.pay_for_reading(end.saturating_sub(start))?;
    let query = Query::Pattern(if matches_case { BytePattern::exact(&bytes) } else { BytePattern::in_any_case(&bytes) });
    let source = machine.reader.source();
    let found = if goes_forward { find_next(source, start, &query) } else { find_previous(source, end, &query) };
    let last = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let found = found.filter(|found| return found.at >= start && found.at.saturating_add(last) <= end);
    return Ok(Value::Whole(found.map_or(-1, |found| return machine.address(found.at))));
}

/// `Checksum(algorithm, start, size)`
fn checksum(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let algorithm = machine.given_whole(given, 0)?;
    let start = if given.len() > 1 { machine.given_place(given, 1)? } else { 0 };
    let size = u64::try_from(machine.given_whole_or(given, 2, 0)?).unwrap_or_default();
    let end = if size == 0 { machine.end() } else { start.saturating_add(size) };
    let name = usize::try_from(algorithm).ok().and_then(|index| return CHECKSUMS.get(index)).copied().unwrap_or_default();
    let kind = match name
    {
        "CHECKSUM_BYTE" | "CHECKSUM_SUM8" | "CHECKSUM_SUM16" | "CHECKSUM_SUM32" | "CHECKSUM_SUM64" => DigestKind::Sum32,
        "CHECKSUM_CRC16" => DigestKind::Crc16,
        "CHECKSUM_CRC32" => DigestKind::Crc32,
        "CHECKSUM_ADLER32" => DigestKind::Adler32,
        _ => return Err(machine.fault("only sums, CRC-16, CRC-32 and Adler-32 are known here")),
    };
    machine.pay_for_reading(end.saturating_sub(start).saturating_mul(4))?;
    let found = digests(machine.reader.source(), start..end, &[kind]).map_err(|message| return machine.fault(message))?;
    let number = found.first().and_then(|(_, digits)| return i128::from_str_radix(digits.trim_start_matches("0x"), 16).ok()).unwrap_or_default();
    return Ok(Value::Whole(match name
    {
        "CHECKSUM_SUM8" => number & 0xFF,
        "CHECKSUM_SUM16" => number & 0xFFFF,
        _ => number,
    }));
}

fn set_order(machine: &mut Machine<'_>, endian: Endian) -> Result<Value, Stop>
{
    machine.endian = endian;
    return Ok(Value::Whole(0));
}

fn set_bits_from_low(machine: &mut Machine<'_>, is_from_low: bool) -> Result<Value, Stop>
{
    machine.bit_order.is_right_to_left = Some(is_from_low);
    return Ok(Value::Whole(0));
}

fn set_bit_padding(machine: &mut Machine<'_>, has_padding: bool) -> Result<Value, Stop>
{
    machine.bit_order.is_padded = has_padding;
    return Ok(Value::Whole(0));
}

/// A template is run to look at a file, which it must not change.
fn left_out(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.warn_once("the template writes into the file, which is left out");
    return Ok(Value::Whole(0));
}
