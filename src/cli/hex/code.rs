//! `hex code` and `assemble`: machine code of a file as text, and text as machine code.

use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{hex, parse_place};
use crate::machine_code::Width;
use crate::machine_code::image::Image;
use crate::machine_code::reading::{Instruction, LONGEST, instructions, pattern_of};
use crate::machine_code::writing::{Naming, PlainNumbers, instruction_bytes};
use crate::prelude::AppError;
use super::{Given, file, limit, print_json_report, told, usage_error};

const HEADER_BYTES: usize = 4096;
const USUAL_COUNT: usize = 24;

fn width(given: &Given) -> Result<Option<Width>, AppError>
{
    return given.parsed("--bits", |bits| return match bits
    {
        "32" => Ok(Width::Bits32),
        "64" => Ok(Width::Bits64),
        other => Err(format!("{other} is neither 32 nor 64")),
    });
}

/// Print instructions, or give them as JSON with the pattern that finds them again in another version.
pub(in crate::cli) fn print_code(given: &Given, code: &[Instruction]) -> Result<(), AppError>
{
    if given.is_json()
    {
        let rows: Vec<_> = code.iter().map(|row| {
            return serde_json::json!({ "at": row.at, "bytes": hex(&row.bytes), "text": row.text, "target": row.target, "memory": row.memory });
        }).collect();
        return print_json_report(&serde_json::json!({ "instructions": rows, "pattern": pattern_of(code) }));
    }
    for row in code
    {
        println!("{:08X}  {:<30} {}", row.at, hex(&row.bytes), row.text);
    }
    println!("pattern: {}", pattern_of(code));
    return Ok(());
}

pub(super) fn code(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let image = Image::of(&file.document.bytes_up_to(0, HEADER_BYTES));
    let address = given.parsed("--address", parse_place)?;
    let place = given.parsed("--at", parse_place)?;
    let (place, address) = match (place, address, &image)
    {
        (Some(_), Some(_), _) => return Err(usage_error("--at is a place in the file and --address one in the running program; give one of them")),
        (Some(place), None, image) => (place, image.as_ref().and_then(|image| return image.address_of(place)).unwrap_or(place)),
        (None, Some(address), Some(image)) => (
            image.place_of(address).ok_or_else(|| return told(format!("{address:#x} is not in this file; it is built for {:#x}", image.base)))?,
            address,
        ),
        (None, Some(_), None) => return Err(told("this file is no Windows program, so it has places and no addresses: --at".to_string())),
        (None, None, Some(image)) => (image.place_of(image.entry).unwrap_or(0), image.entry),
        (None, None, None) => (0, 0),
    };
    let width = width(&given)?.or_else(|| return image.map(|image| return image.width)).unwrap_or(Width::Bits32);
    let most = limit(&given, USUAL_COUNT)?;
    let bytes = file.document.bytes_up_to(place, most.saturating_mul(LONGEST));
    if !given.is_json()
    {
        println!("{} bit, from {place:#x} in the file", width.bits());
    }
    return print_code(&given, &instructions(&bytes, address, width, most));
}

/// `mov eax, 1; ret` as bytes. Plain numbers are decimal, and hex with `0x`.
pub(super) fn assemble(mut given: Given) -> Result<(), AppError>
{
    let text = given.rest("the instructions, with `;` between them")?;
    let mut at = given.parsed("--address", parse_place)?.unwrap_or(0);
    let width = width(&given)?.unwrap_or(Width::Bits32);
    let naming = Naming { place_of: &|_| return None, numbers: PlainNumbers::Decimal };
    let mut all = Vec::new();
    for line in text.split(';').map(str::trim).filter(|line| return !line.is_empty())
    {
        let bytes = instruction_bytes(line, at, width, &naming).map_err(|why| return told(format!("`{line}`: {why}")))?;
        at = at.saturating_add(u64::try_from(bytes.len()).unwrap_or(0));
        all.extend(bytes);
    }
    println!("{}", hex(&all));
    return Ok(());
}
