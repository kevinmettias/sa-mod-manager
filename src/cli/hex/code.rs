//! `hex code` and `assemble`: machine code of a file as text, and text as machine code.

use crate::byte_editing::search::{SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{hex, parse_place};
use crate::machine_code::Width;
use crate::machine_code::image::Image;
use crate::machine_code::reading::{Instruction, LONGEST, instructions, pattern_of};
use crate::machine_code::writing::{Naming, PlainNumbers, instruction_bytes};
use crate::prelude::AppError;
use crate::workspace::byte_files::ByteFile;
use crate::workspace::code_names::CodeNames;
use super::{Given, file, limit, print_json_report, told, usage_error};

const HEADER_BYTES: usize = 4096;
const USUAL_COUNT: usize = 24;
const USUAL_USES: usize = 100;
/// A text that is there more often than this says little about one place.
const MOST_SOUGHT: usize = 1000;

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
/// `meaning` says in words what an instruction speaks of.
pub(in crate::cli) fn print_code(given: &Given, code: &[Instruction], meaning: &dyn Fn(&Instruction) -> Option<String>) -> Result<(), AppError>
{
    if given.is_json()
    {
        let rows: Vec<_> = code.iter().map(|row| {
            return serde_json::json!({ "at": row.at, "bytes": hex(&row.bytes), "text": row.text, "target": row.target, "memory": row.memory, "meaning": meaning(row) });
        }).collect();
        return print_json_report(&serde_json::json!({ "instructions": rows, "pattern": pattern_of(code) }));
    }
    for row in code
    {
        let words = meaning(row).map(|words| return format!("   ; {words}")).unwrap_or_default();
        println!("{:08X}  {:<30} {}{words}", row.at, hex(&row.bytes), row.text);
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
    let names = names_of(&file);
    let meaning = |one: &Instruction| return names.as_ref().and_then(|names| return names.meaning(one, &names.read_file(&file.document)));
    return print_code(&given, &instructions(&bytes, address, width, most), &meaning);
}

/// The names in a program. A file that is none has none.
fn names_of(file: &ByteFile) -> Option<CodeNames>
{
    let is_program = file.document.bytes_up_to(0, 2) == b"MZ";
    let end = usize::try_from(file.document.end()).ok().filter(|_| return is_program)?;
    return CodeNames::of(&file.document.bytes(0, end)?, None);
}

/// Which code of a program uses a place, or a text.
pub(super) fn uses(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    let names = names_of(&file).ok_or_else(|| return told(format!("{} is no Windows program", file.path().display())))?;
    let image = names.image();
    let mut places: Vec<u64> = given.parsed("--address", parse_place)?.into_iter().collect();
    if let Some(at) = given.parsed("--at", parse_place)?
    {
        places.push(image.address_of(at).ok_or_else(|| return told(format!("{at:#x} of the file is nowhere in the running program")))?);
    }
    if places.is_empty()
    {
        let text = given.rest("a text or bytes in the program, or --address or --at")?;
        let found = find_all(&file.document, 0..file.document.end(), &super::finding::query(&given, &text)?, SearchOptions { limit: MOST_SOUGHT, ..SearchOptions::default() });
        places.extend(found.iter().filter_map(|found| return image.address_of(found.at)));
        if places.is_empty()
        {
            return Err(told(format!("`{text}` is not in the program")));
        }
    }
    given.nothing_more()?;
    let read = names.read_file(&file.document);
    let found = names.uses(&places, &read);
    let most = limit(&given, USUAL_USES)?;
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().take(most).map(|used| {
            return serde_json::json!({ "address": used.at, "at": image.place_of(used.at), "text": used.text, "is_code": used.is_code });
        }).collect();
        return print_json_report(&serde_json::json!({ "of": places, "count": found.len(), "uses": rows }));
    }
    for used in found.iter().take(most)
    {
        println!("{:08X}  {}", used.at, used.text);
    }
    let of: Vec<String> = places.iter().take(8).map(|place| return format!("{place:X}")).collect();
    println!("{} uses of {}{}", found.len(), of.join(", "), if found.len() > most { format!(", {most} shown") } else { String::new() });
    return Ok(());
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
