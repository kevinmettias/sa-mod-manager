//! `memory show`, `code`, `structure` and `watch`: what is around a place, and what uses it.

use crate::byte_editing::listing::rows;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{hex, parse_place};
use crate::live_memory::space::{Space, SpaceBytes};
use crate::live_memory::structure::{Likely, members};
use crate::live_memory::system::watch::{Use, WatchOptions, watch};
use crate::machine_code::reading::{LONGEST, instructions};
use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use super::{Given, count, open, print_json_report, told};

pub(super) fn show(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let length = given.parsed("--length", count)?.unwrap_or(256).min(0x1_0000);
    let bytes: Vec<Option<u8>> = (0..length).map(|offset| {
        let mut byte = [0];
        let at = at.checked_add(u64::try_from(offset).ok()?)?;
        return memory.program.read(at, &mut byte).then_some(byte[0]);
    }).collect();
    if given.is_json()
    {
        let bytes: Vec<u8> = bytes.into_iter().map_while(|byte| return byte).collect();
        return print_json_report(&serde_json::json!({ "at": at, "place": memory.program.name_of(at), "bytes": hex(&bytes) }));
    }
    println!("{}", memory.program.name_of(at));
    for row in rows(at, &bytes, 16)
    {
        println!("{row}");
    }
    return Ok(());
}

pub(super) fn code(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let most = given.parsed("--limit", count)?.unwrap_or(24);
    let bytes = SpaceBytes(&memory.program).bytes_up_to(at, most.saturating_mul(LONGEST));
    let code = instructions(&bytes, at, memory.program.width(), most);
    if !given.is_json()
    {
        println!("{}", memory.program.name_of(at));
    }
    return crate::cli::hex::print_code(&given, &code);
}

pub(super) fn structure(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let found = members(&memory.program, at, given.parsed("--length", count)?.unwrap_or(0x100).min(0x1_0000));
    let kind = |likely: &Likely| return match likely
    {
        Likely::Value(kind) => kind.id(),
        Likely::Pointer(_) => "pointer".to_string(),
    };
    if given.is_json()
    {
        let found: Vec<_> = found.iter().map(|member| {
            return serde_json::json!({ "offset": member.offset, "length": member.length, "type": kind(&member.likely), "value": member.text });
        }).collect();
        return print_json_report(&serde_json::json!({ "at": at, "members": found }));
    }
    println!("{}", memory.program.name_of(at));
    for member in found
    {
        println!("+{:04X}  {:<8} {}", member.offset, kind(&member.likely), member.text);
    }
    return Ok(());
}

/// Which instructions write to a place, or read it, or that it is run at all. The game stops for a
/// moment at each.
pub(super) fn watch_place(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Change)?;
    let at = memory.place(&place)?;
    let purpose = if given.has("--runs") { Use::Run } else if given.has("--reads") { Use::Access } else { Use::Write };
    let length = given.parsed("--length", |text| return parse_place(text).and_then(|length| return u32::try_from(length).map_err(|err| return err.to_string())))?;
    let seconds = given.parsed("--for", |text| return text.parse::<u64>().map_err(|_| return format!("`{text}` is no number of seconds")))?.unwrap_or(10);
    let options = WatchOptions { place: at, length: length.unwrap_or(4), purpose, most_time: Duration::from_secs(seconds) };
    if !given.is_json()
    {
        println!("watching {} for {seconds} seconds", memory.program.name_of(at));
    }
    let enough = given.parsed("--limit", count)?.unwrap_or(usize::MAX);
    let hits = watch(&memory.program, &options, &AtomicBool::new(false), &|hits| return hits.len() >= enough).map_err(told)?;
    if given.is_json()
    {
        let hits: Vec<_> = hits.iter().map(|hit| {
            let registers: serde_json::Map<String, serde_json::Value> = hit.registers.iter().map(|(name, value)| return (name.clone(), (*value).into())).collect();
            return serde_json::json!({ "at": hit.at, "place": hit.place, "text": hit.text, "count": hit.count, "registers": registers });
        }).collect();
        return print_json_report(&hits);
    }
    for hit in &hits
    {
        println!("{:<28} {}  ×{}", hit.place, hit.text, hit.count);
        println!("    {}", hit.registers.iter().map(|(name, value)| return format!("{name}={value:X}")).collect::<Vec<_>>().join(" "));
    }
    println!("{} instructions", hits.len());
    return Ok(());
}
