//! The checksums of the 010 Editor, over the file and over bytes of the template.

use super::Table;
use super::checksums::{Remainder, remainder};
use super::texts::write_at;
use crate::machine::{Machine, Stop, Value};
use sa_mod_manager_byte_editing::digest::{DigestKind, digests};
use sa_mod_manager_byte_editing::source::ByteSource;

pub(super) const TEMPLATES: Table = &[("Checksum", checksum)];
pub(super) const WRITERS: Table = &[
    ("ChecksumAlgStr", |machine, given| return written(machine, given, false, true)),
    ("ChecksumAlgBytes", |machine, given| return written(machine, given, false, false)),
    ("ChecksumAlgArrayStr", |machine, given| return written(machine, given, true, true)),
    ("ChecksumAlgArrayBytes", |machine, given| return written(machine, given, true, false)),
];

/// The checksums by the numbers that templates know them by, from 0 on.
const NAMES: [&str; 23] = [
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
    "CHECKSUM_SHA512",
    "CHECKSUM_CRC32C",
    "CHECKSUM_CRC64",
];
/// Read at once while numbers are added up. Every width of a number goes into it.
const WINDOW: usize = 1 << 16;

/// The number of a checksum by its name.
pub(super) fn constant(name: &str) -> Option<i128>
{
    let index = NAMES.iter().position(|own| return *own == name)?;
    return i128::try_from(index).ok();
}

/// The numbers of `width` bytes in `source` added up.
fn sum(source: &dyn ByteSource, width: usize, is_big: bool) -> u64
{
    let mut total = 0_u64;
    let mut at = 0_u64;
    while at < source.end()
    {
        let bytes = source.bytes_up_to(at, WINDOW);
        if bytes.is_empty()
        {
            break;
        }
        for number in bytes.chunks(width)
        {
            let join = |number: u64, byte: &u8| return (number << 8) | u64::from(*byte);
            total = total.wrapping_add(if is_big { number.iter().fold(0, join) } else { number.iter().rev().fold(0, join) });
        }
        at = at.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    }
    return total;
}

/// A checksum over all of `source`, as digits in hex. The two numbers are what the template
/// gives for the polynomial, with its bits the other way round, and to begin with.
fn digits(source: &dyn ByteSource, name: &str, polynomial: Option<u64>, start: Option<u64>) -> Result<String, String>
{
    let cyclic = |width: u32, own: u64, begin: u64, end: u64| {
        let polynomial = polynomial.map_or(own, |given| return given.reverse_bits() >> 64_u32.saturating_sub(width));
        let bytes = source.bytes_up_to(0, usize::try_from(source.end()).unwrap_or(usize::MAX));
        let setup = Remainder { width, start: start.unwrap_or(begin), polynomial, at_end: end, is_input_turned: true, is_output_turned: true };
        return remainder(&bytes, setup);
    };
    let kind = match name
    {
        "CHECKSUM_BYTE" | "CHECKSUM_SUM64" => return Ok(format!("{:016X}", sum(source, 1, false))),
        "CHECKSUM_SHORT_LE" | "CHECKSUM_SHORT_BE" => return Ok(format!("{:016X}", sum(source, 2, name.ends_with("BE")))),
        "CHECKSUM_INT_LE" | "CHECKSUM_INT_BE" => return Ok(format!("{:016X}", sum(source, 4, name.ends_with("BE")))),
        "CHECKSUM_INT64_LE" | "CHECKSUM_INT64_BE" => return Ok(format!("{:016X}", sum(source, 8, name.ends_with("BE")))),
        "CHECKSUM_SUM8" => return Ok(format!("{:02X}", sum(source, 1, false) & 0xFF)),
        "CHECKSUM_SUM16" => return Ok(format!("{:04X}", sum(source, 1, false) & 0xFFFF)),
        "CHECKSUM_SUM32" => return Ok(format!("{:08X}", sum(source, 1, false) & 0xFFFF_FFFF)),
        "CHECKSUM_CRC16" => return Ok(format!("{:04X}", cyclic(16, 0x8005, 0, 0))),
        "CHECKSUM_CRC32" if polynomial.is_some() || start.is_some() => return Ok(format!("{:08X}", cyclic(32, 0x04C1_1DB7, 0xFFFF_FFFF, 0xFFFF_FFFF))),
        "CHECKSUM_CRCCCITT" => DigestKind::Crc16,
        "CHECKSUM_CRC32" => DigestKind::Crc32,
        "CHECKSUM_CRC32C" => DigestKind::Crc32c,
        "CHECKSUM_CRC64" => DigestKind::Crc64,
        "CHECKSUM_ADLER32" => DigestKind::Adler32,
        "CHECKSUM_MD5" => DigestKind::Md5,
        "CHECKSUM_SHA1" => DigestKind::Sha1,
        "CHECKSUM_SHA256" => DigestKind::Sha256,
        "CHECKSUM_SHA512" => DigestKind::Sha512,
        _ => return Err(format!("`{name}` is a checksum that is not known here")),
    };
    let found = digests(source, 0..source.end(), &[kind])?;
    return Ok(found.first().map_or_else(String::new, |(_, digits)| return digits.trim_start_matches("0x").to_ascii_uppercase()));
}

fn name_of(machine: &mut Machine<'_>, given: &[Value]) -> Result<&'static str, Stop>
{
    let number = machine.given_whole(given, 0)?;
    let name = usize::try_from(number).ok().and_then(|index| return NAMES.get(index)).copied();
    return name.ok_or_else(|| return machine.fault(format!("{number} is no checksum")));
}

/// What stands at `index` for the polynomial or the beginning, where -1 is the usual one.
fn unusual(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<Option<u64>, Stop>
{
    let number = machine.given_whole_or(given, index, -1)?;
    return Ok(Some(number).filter(|number| return *number != -1 && *number != i128::from(u32::MAX)).and_then(|number| return u64::try_from(number).ok()));
}

/// The bytes of the file from the place at `index` on, as many as the next value says.
fn stretch(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<Vec<u8>, Stop>
{
    let start = if given.len() > index { machine.given_place(given, index)? } else { 0 };
    let size = u64::try_from(machine.given_whole_or(given, index.saturating_add(1), 0)?).unwrap_or_default();
    let size = if size == 0 { machine.end().saturating_sub(start) } else { size };
    machine.pay_for_reading(size.saturating_mul(4))?;
    let bytes = usize::try_from(size).ok().and_then(|size| return machine.reader.bytes(start, size));
    return bytes.ok_or_else(|| return machine.fault(format!("{size} bytes cannot be read at {:#X}", machine.address(start))));
}

/// `Checksum(algorithm, start, size, polynomial, begin)`
fn checksum(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let name = name_of(machine, given)?;
    let bytes = stretch(machine, given, 1)?;
    let [polynomial, begin] = [unusual(machine, given, 3)?, unusual(machine, given, 4)?];
    let digits = digits(&bytes, name, polynomial, begin).map_err(|message| return machine.fault(message))?;
    // The longer ones are no numbers, so only their first bytes are given back.
    let digits = digits.get(..digits.len().min(16)).unwrap_or_default();
    return Ok(Value::Whole(i128::from_str_radix(digits, 16).unwrap_or_default()));
}

/// `ChecksumAlgStr(algorithm, into, start, size, ignored, polynomial, begin)`, and the same with
/// bytes of the template in the place of `start`. It gives back how long the result is.
fn written(machine: &mut Machine<'_>, given: &[Value], is_array: bool, is_text: bool) -> Result<Value, Stop>
{
    let name = name_of(machine, given)?;
    let bytes = if is_array
    {
        let mut bytes = given.get(2).map(|value| return machine.raw_bytes(value)).transpose()?.unwrap_or_default();
        bytes.truncate(usize::try_from(machine.given_whole_or(given, 3, -1)?).unwrap_or(usize::MAX));
        machine.pay_for(bytes.len())?;
        bytes
    }
    else
    {
        stretch(machine, given, 2)?
    };
    let [polynomial, begin] = [unusual(machine, given, 5)?, unusual(machine, given, 6)?];
    let digits = digits(&bytes, name, polynomial, begin).map_err(|message| return machine.fault(message))?;
    let into = given.get(1..2).unwrap_or_default();
    if is_text
    {
        let length = u64::try_from(digits.len()).unwrap_or(u64::MAX);
        let text = machine.made(digits)?;
        if let Some(into) = into.first()
        {
            machine.store_given(into, text)?;
        }
        return Ok(Value::of_length(length));
    }
    let bytes: Vec<u8> = (0..digits.len() / 2).filter_map(|index| {
        let from = index.saturating_mul(2);
        return u8::from_str_radix(digits.get(from..from.saturating_add(2))?, 16).ok();
    }).collect();
    write_at(machine, into, 0, &bytes)?;
    return Ok(Value::of_length(u64::try_from(bytes.len()).unwrap_or(u64::MAX)));
}
