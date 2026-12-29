//! `hex`: any file as bytes: showing, reading, finding, changing, comparing and patching them, running
//! templates over them, and opening them in another hex editor.

use crate::byte_editing::checksum_rule::ChecksumRule;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::byte_files::ByteFile;
use super::given::{Given, KnownFlags, count};
use super::{print_json_report, usage_error};
use std::ops::Range;

mod changing;
mod checksum;
mod code;
mod finding;
mod following;
mod inner;
mod notes;
mod patching;
mod rows;
mod scripts;
mod showing;
mod templates;
mod texts;
mod tools;
mod watching;

pub(super) use self::code::print_code;
pub(super) use self::templates::run_over;
pub(super) use self::tools::print_started;

const SUBCOMMANDS: &str = "show, read, fields, find, set, replace, remove, change, undo, compare, watch, take, follow, rows, strings, digest, checksum, survey, key, copy, code, uses, assemble, patch, template, templates, script, scripts, note, notes, table, files, repack, split, join, open, tools";

const FLAGS: KnownFlags = KnownFlags {
    with_value: &[
        super::GAME_FLAG, "--profile",
        "--at", "--length", "--columns", "--type", "--limit", "--from", "--shortest", "--search", "--kind", "--as", "--bits", "--address",
        "--out", "--with", "--in", "--set", "--step", "--export", "--depth", "--note", "--files", "--name", "--table", "--every", "--checksum", "--for", "--idle", "--row", "--import",
    ],
    repeated: &["--answer"],
    without: &["--json", "--big", "--any-case", "--insert", "--all", "--dry-run", "--moves", "--fields", "--exact", "--delete", "--mods", "--inside", "--packed"],
};

pub(super) fn told(why: String) -> AppError
{
    return AppError::Usage(why);
}

pub(super) fn handle_hex_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut given = Given::read(arguments, FLAGS)?;
    let subcommand = given.next_word().ok_or_else(|| return usage_error(&format!("hex needs a subcommand: {SUBCOMMANDS}")))?;
    return match subcommand.as_str()
    {
        "show" => showing::show(given),
        "read" => showing::read(given),
        "fields" => showing::fields(given),
        "copy" => showing::copy(given),
        "digest" => showing::digest(given),
        "checksum" => checksum::checksum(given),
        "take" => changing::take(given),
        "survey" => showing::survey_file(given),
        "key" => showing::key(given),
        "find" => finding::find(given),
        "strings" => finding::strings(given),
        "follow" => following::follow_value(given),
        "rows" => rows::rows(given),
        "compare" => finding::compare(given),
        "watch" => watching::watch(given),
        "set" => changing::set(given),
        "replace" => changing::replace(given),
        "remove" => changing::remove(given),
        "change" => changing::change(given),
        "undo" => changing::undo(given),
        "patch" => patching::patch(given),
        "code" => code::code(given),
        "uses" => code::uses(given),
        "assemble" => code::assemble(given),
        "template" => templates::run(given),
        "templates" => templates::list(given),
        "script" => scripts::run(given),
        "scripts" => scripts::list(given),
        "note" => notes::note(given),
        "notes" => notes::notes(given),
        "table" => texts::table(given),
        "files" => inner::files(given),
        "repack" => inner::repack(given),
        "split" => texts::split(given),
        "join" => texts::join(given),
        "open" => tools::open(given),
        "tools" => tools::tools(given),
        other => Err(usage_error(&format!("unknown hex subcommand `{other}`; expected {SUBCOMMANDS}"))),
    };
}

fn file(given: &mut Given) -> Result<ByteFile, AppError>
{
    let path = PathBuf::from(given.word("file")?);
    return ByteFile::open(&path);
}

/// The stretch that `--at` and `--length` name; the whole file without them.
fn stretch(given: &Given, file: &ByteFile) -> Result<Range<u64>, AppError>
{
    let end = file.document.end();
    let at = given.parsed("--at", parse_place)?.unwrap_or(0);
    let length = given.parsed("--length", parse_place)?.unwrap_or_else(|| return end.saturating_sub(at));
    let to = at.checked_add(length).filter(|to| return *to <= end);
    let to = to.ok_or_else(|| return usage_error(&format!("{at:#x} and {length} bytes on is behind the end of the file, {end:#x}")))?;
    return Ok(at..to);
}

/// The bytes of a stretch that is small enough to hold.
fn held(file: &ByteFile, range: &Range<u64>) -> Result<Vec<u8>, AppError>
{
    let length = usize::try_from(range.end.saturating_sub(range.start)).map_err(|err| return told(err.to_string()))?;
    let bytes = file.document.bytes(range.start, length);
    return bytes.ok_or_else(|| return told(format!("{} cannot be read at {:#x}", file.path().display(), range.start)));
}

/// Write what was changed: into the file, or to the new one that `--out` names.
fn finish(given: &Given, mut file: ByteFile, reason: &str) -> Result<(), AppError>
{
    if let Some(rule) = given.value("--checksum")
    {
        file.keep_checksum(ChecksumRule::parse(rule).map_err(told)?)?;
    }
    let has_new_checksum = !given.has("--exact") && file.mend_checksum()?;
    let changed = file.document.changed_stretches();
    if !file.document.is_changed() || changed.is_empty() && file.document.keeps_places()
    {
        println!("nothing changed: the bytes were like that already");
        return Ok(());
    }
    if file.document.keeps_places()
    {
        for stretch in changed.iter().take(20)
        {
            let length = usize::try_from(stretch.length.min(16)).unwrap_or(16);
            let before = file.document.original().bytes_up_to(stretch.at, length);
            let after = file.document.bytes_up_to(stretch.at, length);
            let hex = crate::byte_editing::values::hex;
            let more = if stretch.length > 16 { " …" } else { "" };
            println!("{:08X}  {}{more} -> {}{more}", stretch.at, hex(&before), hex(&after));
        }
        if let Some(more) = changed.len().checked_sub(20).filter(|more| return *more > 0)
        {
            println!("and {more} more places");
        }
    }
    else
    {
        println!("the file has {} bytes, it had {}", file.document.end(), file.document.original().end());
    }
    if has_new_checksum
    {
        println!("the checksum of the save is set to what it needs; --exact leaves it");
    }
    if given.has("--dry-run")
    {
        println!("dry run: nothing was written");
        return Ok(());
    }
    if let Some(path) = given.value("--out")
    {
        file.write_copy(Path::new(path))?;
        println!("written to {path}");
        return Ok(());
    }
    let written = file.write(reason)?;
    println!("written to {}", file.path().display());
    println!("backup: {}", written.backup);
    return Ok(());
}

fn limit(given: &Given, usual: usize) -> Result<usize, AppError>
{
    return Ok(given.parsed("--limit", count)?.unwrap_or(usual));
}
