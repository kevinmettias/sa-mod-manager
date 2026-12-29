//! `hex set`, `replace`, `remove`, `change` and `undo`: writing bytes into a file.

use crate::byte_editing::comparison::{by_place, taken_over, with_moves};
use crate::byte_editing::search::{SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::transforms::{Transform, transformed};
use crate::byte_editing::values::{ValueKind, parse_place, parse_typed};
use crate::prelude::{AppError, PathBuf};
use crate::workspace::byte_files::take_back_edit;
use super::finding::query;
use super::texts::given_table;
use super::{Given, file, finish, held, stretch, told, usage_error};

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
    let bytes = match given_table(&given)?
    {
        Some(table) => table.encode(&value).map_err(told)?,
        None => typed_bytes(&value)?,
    };
    let done = if given.has("--insert") { file.document.insert(at, &bytes) } else { file.document.overwrite(at, &bytes) };
    done.map_err(told)?;
    return finish(&given, file, &format!("hex set {at:#x} {value}"));
}

/// Take over what another file has: everywhere, in the stretch that `--at` and `--length` name, or in the places whose
/// name has the words of `--search` in it.
pub(super) fn take(mut given: Given) -> Result<(), AppError>
{
    let mut into = file(&mut given)?;
    let other = file(&mut given)?;
    given.nothing_more()?;
    let differences = if given.has("--moves") { with_moves(into.held_bytes()?, other.held_bytes()?) } else { by_place(&into.document, &other.document) };
    let stretches: Vec<Option<std::ops::Range<u64>>> = match given.value("--search")
    {
        Some(name) =>
        {
            let fields = into.save_fields().map(|layout| return layout.fields).unwrap_or_default();
            let meant = fields.iter().filter(|field| return !field.in_file_name && field.path.to_lowercase().contains(&name.to_lowercase()));
            let wide = |number: usize| return u64::try_from(number).unwrap_or(u64::MAX);
            let mut found: Vec<_> = meant.map(|field| return wide(field.offset)..wide(field.offset.saturating_add(field.length))).collect();
            if found.is_empty()
            {
                return Err(told(format!("no place of this file is called `{name}`; `hex fields` lists the names")));
            }
            found.sort_by_key(|range| return range.start);
            found.dedup_by(|next, before| {
                // Two names can stand for the same bytes, or for parts of each other.
                let is_joined = next.start < before.end;
                before.end = if is_joined { before.end.max(next.end) } else { before.end };
                return is_joined;
            });
            found.into_iter().map(Some).collect()
        }
        None if given.value("--at").is_some() => vec![Some(stretch(&given, &into)?)],
        None => vec![None],
    };
    let mut changes = Vec::new();
    for only in &stretches
    {
        changes.extend(taken_over(&other.document, &differences, only.as_ref()).map_err(told)?);
    }
    into.document.replace_all("Taken over", &changes).map_err(told)?;
    return finish(&given, into, &format!("hex take from {}", other.path().display()));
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

/// Compute new bytes for a stretch out of the ones that are there.
pub(super) fn change(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    let name = given.word(&format!("what to do: {}", Transform::NAMES.join(", ")))?;
    given.nothing_more()?;
    place(&given)?;
    let range = stretch(&given, &file)?;
    let transform = Transform::parse(&name, given.value("--with"), given.value("--type").unwrap_or("u8")).map_err(|why| return usage_error(&why))?;
    let bytes = transformed(&held(&file, &range)?, &transform).map_err(told)?;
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
