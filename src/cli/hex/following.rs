//! `hex follow`: where a value is kept that is known in several files, such as the money in two saves.

use crate::byte_editing::values::{Endian, NumberKind, ValueKind};
use crate::live_memory::follow::follow;
use crate::prelude::{AppError, PathBuf};
use crate::workspace::byte_files::ByteFile;
use super::{Given, limit, print_json_report, told, usage_error};

const USUAL_PLACES: usize = 40;

fn kind_of(given: &Given) -> Result<Option<(NumberKind, Endian)>, AppError>
{
    let Some(name) = given.value("--type") else
    {
        return Ok(None);
    };
    return match ValueKind::parse(name).map_err(told)?
    {
        ValueKind::Number(kind, endian) => Ok(Some((kind, endian))),
        _ => Err(usage_error("--type has to be a kind of number here; `hex find` looks for texts and bytes")),
    };
}

pub(super) fn follow_value(mut given: Given) -> Result<(), AppError>
{
    let (mut files, mut wishes) = (Vec::new(), Vec::new());
    while let Some(path) = given.next_word()
    {
        files.push(ByteFile::open(&PathBuf::from(&path))?);
        wishes.push(given.next_word().ok_or_else(|| return usage_error(&format!("say what the value is in {path}: a number, `up`, `down`, `changed`, `same` or `unknown`")))?);
    }
    let bytes: Vec<&[u8]> = files.iter().map(ByteFile::held_bytes).collect::<Result<_, _>>()?;
    let wishes: Vec<&str> = wishes.iter().map(String::as_str).collect();
    let most = limit(&given, USUAL_PLACES)?;
    let found = follow(&bytes, &wishes, kind_of(&given)?, most).map_err(told)?;
    let fields = files.first().and_then(ByteFile::save_fields).map(|layout| return layout.fields).unwrap_or_default();
    let name_of = |at: u64| {
        let at = usize::try_from(at).unwrap_or(usize::MAX);
        return fields.iter().find(|field| return !field.in_file_name && at >= field.offset && at < field.offset.saturating_add(field.length)).map(|field| return field.path.as_str());
    };
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().map(|one| {
            let kind = ValueKind::Number(one.kind, one.endian).id();
            return serde_json::json!({ "at": one.at, "places": one.places, "from_end": one.is_from_end, "type": kind, "times": one.factor, "values": one.values, "name": name_of(one.at) });
        }).collect();
        return print_json_report(&rows);
    }
    for one in &found
    {
        let kind = ValueKind::Number(one.kind, one.endian).id();
        let times = if one.factor == 1 { String::new() } else { format!("  kept {} times as large", one.factor) };
        let from_end = if one.is_from_end { "  counted from the end" } else { "" };
        let name = name_of(one.at).map(|name| return format!("  {name}")).unwrap_or_default();
        let is_moved = !one.is_from_end && one.places.iter().any(|place| return *place != one.at);
        let moved = if is_moved { format!("  at {}", one.places.iter().map(|place| return format!("{place:X}")).collect::<Vec<_>>().join(", ")) } else { String::new() };
        println!("{:08X}  {kind:<6} {}{times}{from_end}{moved}{name}", one.at, one.values.join("  "));
    }
    match found.len()
    {
        0 => println!("no place has this in all {} files; a save can be packed, or keep the value in another way", files.len()),
        1 => println!("1 place; `hex set <file> <type>:<value> --at <place>` changes it"),
        count if count == most => println!("{count} places, and there may be more; one more save with another value leaves fewer"),
        count => println!("{count} places; a save can keep a value more than once, and one more save with another value leaves fewer"),
    }
    return Ok(());
}
