//! `hex set`, `replace`, `remove`, `change` and `undo`: writing bytes into a file.

use crate::byte_editing::search::{SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::transforms::{Transform, transformed};
use crate::byte_editing::values::{Endian, NumberKind, ValueKind, parse_place, parse_typed};
use crate::prelude::{AppError, PathBuf};
use crate::workspace::byte_files::take_back_edit;
use super::finding::query;
use super::{Given, file, finish, held, stretch, told, usage_error};

const TRANSFORMS: &str = "fill, xor, and, or, not, add, multiply, rotate, swap, reverse";

fn place(given: &Given) -> Result<u64, AppError>
{
    return given.parsed("--at", parse_place)?.ok_or_else(|| return usage_error("--at says where to write"));
}

/// The bytes that `i32:5000`, `text:abc` or `hex:90 90` stands for. Without a kind they are hex.
fn typed_bytes(text: &str) -> Result<Vec<u8>, AppError>
{
    let (kind, value) = parse_typed(text).map_err(told)?;
    return kind.encode(&value).map_err(told);
}

pub(super) fn set(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    let value = given.rest("the value to write, such as i32:5000 or hex:90 90")?;
    let at = place(&given)?;
    let bytes = typed_bytes(&value)?;
    let done = if given.has("--insert") { file.document.insert(at, &bytes) } else { file.document.overwrite(at, &bytes) };
    done.map_err(told)?;
    return finish(&given, file, &format!("hex set {at:#x} {value}"));
}

pub(super) fn replace(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    let sought = given.word("what to replace")?;
    let value = given.word("what to write in its place")?;
    given.nothing_more()?;
    let query = query(&given, &sought)?;
    let kind = ValueKind::parse(given.value("--type").unwrap_or("hex")).map_err(told)?;
    let bytes = kind.encode(&value).map_err(told)?;
    let options = SearchOptions { may_overlap: false, ..SearchOptions::default() };
    let found = find_all(&file.document, 0..file.document.end(), &query, options);
    if found.is_empty()
    {
        return Err(told(format!("`{sought}` is not in {}", file.path().display())));
    }
    if found.len() > 1 && !given.has("--all")
    {
        let places = found.iter().take(8).map(|found| return format!("{:#x}", found.at)).collect::<Vec<_>>().join(", ");
        return Err(told(format!("`{sought}` is there {} times ({places}); --all replaces every one, `hex set --at` one", found.len())));
    }
    let changes: Vec<_> = found
        .iter()
        .map(|found| return (found.at..found.at.saturating_add(u64::try_from(found.length).unwrap_or(0)), bytes.clone()))
        .collect();
    file.document.replace_all("replace", &changes).map_err(told)?;
    return finish(&given, file, &format!("hex replace {sought} by {value}"));
}

pub(super) fn remove(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    given.nothing_more()?;
    place(&given)?;
    if given.value("--length").is_none()
    {
        return Err(usage_error("--length says how many bytes to remove"));
    }
    let range = stretch(&given, &file)?;
    let reason = format!("hex remove {:#x} to {:#x}", range.start, range.end);
    file.document.remove(range).map_err(told)?;
    return finish(&given, file, &reason);
}

fn transform(given: &Given, name: &str) -> Result<Transform, AppError>
{
    let with = || return given.value("--with").ok_or_else(|| return usage_error(&format!("`{name}` needs --with")));
    let key = || return typed_bytes(with()?);
    let number = || -> Result<(NumberKind, Endian, f64), AppError> {
        let kind = ValueKind::parse(given.value("--type").unwrap_or("u8")).map_err(told)?;
        let ValueKind::Number(kind, endian) = kind else
        {
            return Err(usage_error("--type has to be a kind of number here"));
        };
        let by = with()?;
        return Ok((kind, endian, by.parse().map_err(|_| return usage_error(&format!("--with {by} is no number")))?));
    };
    let whole = || return with()?.parse::<u32>().map_err(|_| return usage_error("--with has to be a whole number here"));
    return Ok(match name
    {
        "fill" => Transform::Fill(key()?),
        "xor" => Transform::Xor(key()?),
        "and" => Transform::And(key()?),
        "or" => Transform::Or(key()?),
        "not" => Transform::Not,
        "add" => number().map(|(kind, endian, by)| return Transform::Add { kind, endian, by })?,
        "multiply" => number().map(|(kind, endian, by)| return Transform::Multiply { kind, endian, by })?,
        "rotate" => Transform::RotateLeft(whole()?),
        "swap" => Transform::SwapGroups(usize::try_from(whole()?).unwrap_or(0)),
        "reverse" => Transform::Reverse,
        other => return Err(usage_error(&format!("unknown change `{other}`; there are {TRANSFORMS}"))),
    });
}

/// Compute new bytes for a stretch out of the ones that are there.
pub(super) fn change(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    let name = given.word(&format!("what to do: {TRANSFORMS}"))?;
    given.nothing_more()?;
    place(&given)?;
    let range = stretch(&given, &file)?;
    let bytes = transformed(&held(&file, &range)?, &transform(&given, &name)?).map_err(told)?;
    let reason = format!("hex {name} {:#x} to {:#x}", range.start, range.end);
    file.document.replace(&name, range, &bytes).map_err(told)?;
    return finish(&given, file, &reason);
}

pub(super) fn undo(mut given: Given) -> Result<(), AppError>
{
    let path = PathBuf::from(given.word("file")?);
    given.nothing_more()?;
    let what = take_back_edit(&path)?;
    println!("taken back in {}: {what}", path.display());
    return Ok(());
}
