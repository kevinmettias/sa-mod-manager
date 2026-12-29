//! `hex show`, `read`, `fields`, `copy`, `digest` and `survey`: what is in a file.

use crate::byte_editing::digest::{DigestKind, digests};
use crate::byte_editing::inspector::readings;
use crate::byte_editing::listing::{CopyStyle, rows};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::laid_key::find_key;
use crate::byte_editing::survey::survey;
use crate::byte_editing::values::{Endian, hex, parse_place};
use crate::prelude::AppError;
use super::texts::given_table;
use super::{Given, count, file, held, print_json_report, stretch, told, usage_error};

const USUAL_BYTES: u64 = 256;
const USUAL_COLUMNS: usize = 16;

pub(super) fn show(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let end = file.document.end();
    let at = given.parsed("--at", parse_place)?.unwrap_or(0).min(end);
    let length = given.parsed("--length", parse_place)?.unwrap_or(USUAL_BYTES).min(end.saturating_sub(at));
    let columns = given.parsed("--columns", count)?.unwrap_or(USUAL_COLUMNS).clamp(1, 64);
    let bytes = held(&file, &(at..at.saturating_add(length)))?;
    if given.is_json()
    {
        return print_json_report(&serde_json::json!({ "file": file.path(), "size": end, "at": at, "bytes": hex(&bytes) }));
    }
    let table = given_table(&given)?;
    let letters = table.as_ref().map(|table| return table.cells(&bytes)).unwrap_or_default();
    let mut lines = letters.chunks(columns);
    let bytes: Vec<Option<u8>> = bytes.iter().copied().map(Some).collect();
    for row in rows(at, &bytes, columns)
    {
        // With a table its letters stand in place of the usual ones, which mean nothing then.
        let own = lines.next().map(|line| return line.iter().map(|text| return text.unwrap_or(".")).collect::<String>().replace('\n', " "));
        let usual = row.len().saturating_sub(columns.min(row.len()));
        println!("{}", own.map_or_else(|| return row.clone(), |own| return format!("{} {own}", row.get(..usual).unwrap_or(&row).trim_end())));
    }
    if at.saturating_add(length) < end
    {
        println!("{length} of {end} bytes; --at and --length show others");
    }
    return Ok(());
}

pub(super) fn read(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let at = given.parsed("--at", parse_place)?.unwrap_or(0);
    let endian = if given.has("--big") { Endian::Big } else { Endian::Little };
    let found = readings(&file.document, at, endian);
    if found.is_empty()
    {
        return Err(told(format!("there is nothing at {at:#x}; the file has {} bytes", file.document.end())));
    }
    let field = file.save_fields().and_then(|fields| {
        return fields.fields.into_iter().find(|field| {
            let start = u64::try_from(field.offset).unwrap_or(u64::MAX);
            let length = u64::try_from(field.length).unwrap_or(0);
            return !field.in_file_name && at >= start && at < start.saturating_add(length);
        });
    });
    if given.is_json()
    {
        let read: serde_json::Map<String, serde_json::Value> = found.iter().map(|row| return (row.name.to_string(), row.text.clone().into())).collect();
        let name = field.map(|field| return field.path);
        return print_json_report(&serde_json::json!({ "at": at, "field": name, "readings": read }));
    }
    if let Some(field) = field
    {
        println!("{}: {}  {}", field.path, field.value, field.description);
    }
    for row in found
    {
        println!("{:<14} {}", row.name, row.text);
    }
    return Ok(());
}

pub(super) fn fields(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let fields = file.save_fields().ok_or_else(|| {
        return told(format!("no package has names for the places of {}", file.path().display()));
    })?;
    let search = given.value("--search").unwrap_or_default().to_lowercase();
    let is_sought = |path: &str, words: &str| return path.to_lowercase().contains(&search) || words.to_lowercase().contains(&search);
    let mut found = fields.fields;
    found.retain(|field| return !field.in_file_name && is_sought(&field.path, &field.description));
    if given.is_json()
    {
        return print_json_report(&found);
    }
    for field in &found
    {
        println!("{:08X} {:>5}  {:<8} {} = {}  {}", field.offset, field.length, field.kind.name(), field.path, field.value, field.description);
    }
    println!("{} fields of {}", found.len(), fields.format);
    return Ok(());
}

pub(super) fn copy(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let names = || return CopyStyle::ALL.map(CopyStyle::id).join(", ");
    let style = given.value("--as").unwrap_or("hex");
    let style = CopyStyle::from_id(style).ok_or_else(|| return usage_error(&format!("--as {style}: there are {}", names())))?;
    println!("{}", style.write(&held(&file, &stretch(&given, &file)?)?));
    return Ok(());
}

pub(super) fn digest(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let names = || return DigestKind::ALL.iter().map(|kind| return kind.id()).collect::<Vec<_>>().join(", ");
    let kinds = match given.value("--kind")
    {
        Some(kind) => vec![DigestKind::from_id(kind).ok_or_else(|| return usage_error(&format!("--kind {kind}: there are {}", names())))?],
        None => DigestKind::ALL.to_vec(),
    };
    let found = digests(&file.document, stretch(&given, &file)?, &kinds).map_err(told)?;
    if given.is_json()
    {
        let found: serde_json::Map<String, serde_json::Value> = found.into_iter().map(|(kind, text)| return (kind.id().to_string(), text.into())).collect();
        return print_json_report(&found);
    }
    for (kind, text) in found
    {
        println!("{:<14} {text}", kind.id());
    }
    return Ok(());
}

/// How random the bytes are, block by block: packed and encrypted parts are near 8 bits a byte.
/// The key that a game laid over a file again and again, worked out from the file alone.
pub(super) fn key(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let found = find_key(file.held_bytes()?);
    if given.is_json()
    {
        return print_json_report(&found.map(|found| return serde_json::json!({ "key": hex(&found.key), "length": found.key.len(), "from": found.from, "is_text": found.is_text })));
    }
    let Some(found) = found else
    {
        println!("no key lies over it again and again: it is plain, packed, or encrypted in a way that cannot be guessed");
        return Ok(());
    };
    let key = hex(&found.key);
    println!("{key}");
    println!("this key of {} bytes lies over {} from {:#x} on", found.key.len(), if found.is_text { "a text" } else { "the file" }, found.from);
    println!("`hex change <file> xor --with \"{key}\" --at {:#x} --out <new file>` takes it off, and the same with that file lays it over again", found.from);
    return Ok(());
}

pub(super) fn survey_file(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let blocks = u64::try_from(super::limit(&given, 32)?).unwrap_or(32);
    let (histogram, shares) = survey(&file.document, blocks).map_err(told)?;
    if given.is_json()
    {
        let shares: Vec<_> = shares.iter().map(|block| return serde_json::json!({ "at": block.at, "entropy": block.entropy })).collect();
        return print_json_report(&serde_json::json!({ "size": histogram.total, "entropy": histogram.entropy(), "counts": histogram.counts, "blocks": shares }));
    }
    println!("{} bytes, {:.2} of 8 bits a byte", histogram.total, histogram.entropy());
    for block in shares
    {
        let filled = (0..32u32).map(|step| return if f64::from(step) < block.entropy * 4.0 { '#' } else { '.' }).collect::<String>();
        println!("{:08X}  {filled}  {:.2}", block.at, block.entropy);
    }
    let mut common: Vec<(usize, u64)> = histogram.counts.iter().copied().enumerate().collect();
    common.sort_by_key(|(_, count)| return std::cmp::Reverse(*count));
    let common = common.iter().take(8).map(|(byte, count)| return format!("{byte:02X} ×{count}")).collect::<Vec<_>>().join("  ");
    println!("most common: {common}");
    return Ok(());
}
