//! Naming what a package writes that the program does not know: a misspelled field or operation
//! that is read past leaves the package without what its author asked for, and nobody told.

use super::contract::is_later_contract;
use super::manifest::PACKAGE_MANIFEST_NAME;
use super::parse_toml_table;
use crate::prelude::*;

/// The fields a capability file may have, table by table. The path of a table is written with dots
/// and without its place in a list: `saves.variant` for the `[[saves.variant]]` entries, and an
/// empty path for the top of the file. A table that is not listed holds names the package chooses.
///
/// A field that is no longer supported stays in the list when the parser refuses it with what to
/// write instead.
pub(super) type KnownFields = [(&'static str, &'static [&'static str])];

/// The table of the capability file at `path`, or why it holds a field nothing reads.
///
/// In a package that is made for a later manager such a field is one that manager added, so the
/// table comes without it.
pub(super) fn parse_known_fields(path: &Path, known: &KnownFields) -> Result<toml::Table, String>
{
    let mut root = parse_toml_table(path)?;
    let mut problems = Vec::new();
    collect_unknown(&root, "", known, &mut problems);
    if problems.is_empty()
    {
        return Ok(root);
    }
    if is_for_later_manager(path)
    {
        leave_out_unknown(&mut root, "", known);
        return Ok(root);
    }
    return Err(format!("{} {}", path.display(), problems.join("; ")));
}

/// Whether the package with the capability file at `path` says that it is made for a later manager.
fn is_for_later_manager(path: &Path) -> bool
{
    let manifest = path.parent().and_then(|folder| return parse_toml_table(&folder.join(PACKAGE_MANIFEST_NAME)).ok());
    return manifest.is_some_and(|table| {
        return table.get("contract").and_then(toml::Value::as_str).is_some_and(is_later_contract);
    });
}

fn leave_out_unknown(table: &mut toml::Table, table_path: &str, known: &KnownFields)
{
    let Some((_, fields)) = known.iter().find(|(path, _)| return *path == table_path) else
    {
        return;
    };
    table.retain(|key, _| return fields.contains(&&*key));
    for (key, value) in table.iter_mut()
    {
        let inner_path = path_within(table_path, key);
        let entries = match value
        {
            toml::Value::Array(entries) => entries.as_mut_slice(),
            single => std::slice::from_mut(single),
        };
        for inner in entries.iter_mut().filter_map(toml::Value::as_table_mut)
        {
            leave_out_unknown(inner, &inner_path, known);
        }
    }
}

/// The path of the table `key` inside the table at `table_path`.
fn path_within(table_path: &str, key: &str) -> String
{
    return if table_path.is_empty() { key.to_string() } else { format!("{table_path}.{key}") };
}

/// Which table a field stands in, with the name of the entry where it has one; empty for the top
/// of the file.
fn place_of(table: &toml::Table, table_path: &str) -> String
{
    if table_path.is_empty()
    {
        return String::new();
    }
    let name = ["id", "name"].iter().find_map(|key| return table.get(*key).and_then(toml::Value::as_str));
    return match name
    {
        Some(name) => format!(" in `{table_path}` `{name}`"),
        None => format!(" in `{table_path}`"),
    };
}

fn collect_unknown(
    table: &toml::Table,
    table_path: &str,
    known: &KnownFields,
    problems: &mut Vec<String>,
)
{
    let Some((_, fields)) = known.iter().find(|(path, _)| return *path == table_path) else
    {
        return;
    };
    for (key, value) in table
    {
        if !fields.contains(&key.as_str())
        {
            let place = place_of(table, table_path);
            let problem = unknown_field(key, &place, fields);
            if !problems.contains(&problem)
            {
                problems.push(problem);
            }
            continue;
        }
        let inner_path = path_within(table_path, key);
        let entries = match value
        {
            toml::Value::Array(entries) => entries.as_slice(),
            single => std::slice::from_ref(single),
        };
        for inner in entries.iter().filter_map(toml::Value::as_table)
        {
            collect_unknown(inner, &inner_path, known, problems);
        }
    }
}

fn unknown_field(key: &str, place: &str, known: &[&str]) -> String
{
    return match misspelled_name(key, known.iter().copied())
    {
        Some(name) => format!("field `{key}`{place} is not known; did you mean `{name}`?"),
        None => format!("field `{key}`{place} is not known; use {}", known.join(", ")),
    };
}

/// The known name that somebody meant who wrote this one, in capitals or not.
pub fn misspelled_name<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> Option<&'a str>
{
    let name = name.to_lowercase();
    return known
        .map(|candidate| return (edit_distance(&name, &candidate.to_lowercase()), candidate))
        .filter(|(slips, _)| return *slips <= allowed_slips(&name))
        .min_by_key(|(slips, _)| return *slips)
        .map(|(_, candidate)| return candidate);
}

/// How many letters a misspelled name of this length may have wrong and still be recognised.
fn allowed_slips(name: &str) -> usize
{
    const LETTERS_PER_SLIP: usize = 3;
    return name.chars().count().div_ceil(LETTERS_PER_SLIP);
}

/// The known name that takes the fewest changed letters to reach from `name`.
pub(super) fn nearest_name<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> Option<&'a str>
{
    return known.min_by_key(|candidate| return edit_distance(name, candidate));
}

/// How many letters have to be added, left out or changed to turn one text into the other.
fn edit_distance(from: &str, to: &str) -> usize
{
    let to: Vec<char> = to.chars().collect();
    // The distances from the letters read so far to every beginning of the other text.
    let mut distances: Vec<usize> = (0..=to.len()).collect();
    for (row, letter) in from.chars().enumerate()
    {
        let mut next = vec![row.saturating_add(1)];
        let changes = to.iter().zip(&distances);
        let removals = distances.iter().skip(1);
        for ((other, &change), &removal) in changes.zip(removals)
        {
            let added = next.last().copied().unwrap_or(row).saturating_add(1);
            let changed = change.saturating_add(usize::from(*other != letter));
            next.push(added.min(changed).min(removal.saturating_add(1)));
        }
        distances = next;
    }
    return distances.last().copied().unwrap_or(0);
}

#[cfg(test)]
mod tests;
