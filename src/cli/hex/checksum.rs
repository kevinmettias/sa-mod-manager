//! `hex checksum`: finding out how a file keeps its checksum, and setting one that fits.

use crate::byte_editing::checksum_rule::ChecksumRule;
use crate::prelude::{AppError, PathBuf};
use crate::workspace::byte_files::ByteFile;
use super::{Given, file, finish, print_json_report, told};

pub(super) fn checksum(mut given: Given) -> Result<(), AppError>
{
    let mut open = file(&mut given)?;
    if let Some(rule) = given.value("--set")
    {
        given.nothing_more()?;
        let rule = ChecksumRule::parse(rule).map_err(told)?;
        open.set_checksum(&rule)?;
        return finish(&given, open, &format!("hex checksum {rule}"));
    }
    let others: Vec<ByteFile> = std::iter::from_fn(|| return given.next_word()).map(|path| return ByteFile::open(&PathBuf::from(path))).collect::<Result<_, _>>()?;
    let rules = open.checksum_rules(&others.iter().collect::<Vec<_>>(), &|_| return true)?;
    if given.is_json()
    {
        let rows: Vec<_> = rules.iter().map(|rule| {
            let stored = rule.stored_in(open.document.length());
            return serde_json::json!({ "rule": rule.to_string(), "way": rule.way.id(), "at": stored.map(|stored| return stored.start), "length": rule.way.size() });
        }).collect();
        return print_json_report(&rows);
    }
    for rule in &rules
    {
        println!("{rule}");
    }
    let known = open.save_fields().is_some_and(|fields| return fields.checksum.is_some());
    if known
    {
        println!("this is a save whose checksum the manager knows and keeps right by itself");
        return Ok(());
    }
    match rules.first()
    {
        Some(rule) => println!("with --checksum \"{rule}\", `hex set`, `replace`, `change` and the others keep it right"),
        None if others.is_empty() => println!("no usual checksum was found; name a second file of the same kind to look for short ones as well"),
        None => println!("no usual checksum fits all {} files", others.len().saturating_add(1)),
    }
    return Ok(());
}
