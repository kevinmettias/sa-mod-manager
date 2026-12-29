//! `hex files`: the files that stand inside of a file, of all files of a folder or of every mod, and taking them out.

use crate::byte_editing::inner_files::{InnerFile, InnerSearch, inner_files};
use crate::prelude::{AppError, Path, PathBuf, human_bytes};
use crate::byte_editing::values::parse_place;
use crate::workspace::byte_files::{ByteFile, files_of_folder, files_of_mods, repack_part, take_out_files, told_lengths};
use super::{Given, finish, limit, print_json_report, stretch, usage_error};

const USUAL_FILES: usize = 10_000;

/// Whether somebody means this file with `text`: its ending, or what it is.
fn is_meant(file: &InnerFile, text: &str) -> bool
{
    let text = text.to_lowercase();
    return file.ending == text || file.content() == text || file.name.to_lowercase().contains(&text) || file.note.to_lowercase().contains(&text);
}

/// The files that `--search` asks for in one, and where they were written when `--files` names a folder. `from` is
/// what their names begin with.
fn files_in(given: &Given, open: &ByteFile, from: &str) -> Result<(Vec<InnerFile>, Vec<PathBuf>), AppError>
{
    let search = InnerSearch { range: stretch(given, open)?, goes_inside: given.has("--inside"), limit: limit(given, USUAL_FILES)? };
    let mut found = inner_files(&open.document, &search, &|_| return true);
    found.retain(|file| return given.value("--search").is_none_or(|text| return is_meant(file, text)));
    let Some(folder) = given.value("--files").filter(|_| return !found.is_empty()) else
    {
        return Ok((found, Vec::new()));
    };
    let written = take_out_files(&open.document, &found, from, !given.has("--packed"), Path::new(folder), &|_| return true)?;
    return Ok((found, written));
}

fn json_of(found: &[InnerFile], written: &[PathBuf]) -> serde_json::Value
{
    return found.iter().enumerate().map(|(index, file)| {
        return serde_json::json!({
            "at": file.at, "length": file.length, "kind": file.ending, "name": file.name, "note": file.note,
            "unpacked_length": file.packed.map(|packed| return packed.length), "unpacked_kind": file.packed.map(|packed| return packed.ending),
            "written": written.get(index),
        });
    }).collect();
}

fn print_rows(found: &[InnerFile])
{
    for file in found
    {
        let inside = file.packed.map(|packed| return format!("{} when unpacked, {}", human_bytes(packed.length), packed.ending)).unwrap_or_default();
        let note = [file.note.as_str(), &inside].into_iter().filter(|part| return !part.is_empty()).collect::<Vec<_>>().join(", ");
        println!("{:08X}  {:<5} {:>10}  {:<14} {note}", file.at, file.ending, human_bytes(file.length), file.name);
    }
}

fn counted(count: usize) -> String
{
    return format!("{count} {}", if count == 1 { "file" } else { "files" });
}

/// The files in every file of a folder, or with `--mods` of each mod of the game.
fn files_of_many(given: &Given, folder: Option<&Path>) -> Result<(), AppError>
{
    let names: Vec<String> = given.value("--name").map(|names| return names.split(';').map(|name| return name.trim().to_string()).collect()).unwrap_or_default();
    let groups = match folder
    {
        Some(folder) => files_of_folder(folder, &names)?,
        None => files_of_mods(&given.game_root(), &names)?,
    };
    let (mut looked_at, mut count, mut written_count) = (0_usize, 0_usize, 0_usize);
    let (mut rows, mut not_read) = (Vec::new(), Vec::new());
    for (group, path) in groups.iter().flat_map(|group| return group.files.iter().map(move |path| return (group, path)))
    {
        let name = path.strip_prefix(&group.root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let shown = if group.name.is_empty() { name } else { format!("{}: {name}", group.name) };
        let open = match ByteFile::open(path)
        {
            Ok(open) => open,
            Err(why) =>
            {
                not_read.push(format!("{shown}: {why}"));
                continue;
            }
        };
        looked_at = looked_at.saturating_add(1);
        // Files of the same name in two folders must not get the same name when they are taken out.
        let from: String = shown.chars().map(|letter| return if matches!(letter, '/' | ':' | ' ') { '_' } else { letter }).collect();
        let (found, written) = files_in(given, &open, &from)?;
        if found.is_empty()
        {
            continue;
        }
        count = count.saturating_add(found.len());
        written_count = written_count.saturating_add(written.len());
        if given.is_json()
        {
            let owner = Some(&group.name).filter(|name| return !name.is_empty());
            rows.push(serde_json::json!({ "mod": owner, "file": path, "files": json_of(&found, &written) }));
            continue;
        }
        println!("{shown}");
        print_rows(&found);
    }
    if given.is_json()
    {
        return print_json_report(&serde_json::json!({ "searched": looked_at, "in": rows, "not_read": not_read }));
    }
    for one in &not_read
    {
        println!("not read: {one}");
    }
    match given.value("--files")
    {
        Some(folder) => println!("{} written to {folder}", counted(written_count)),
        None => println!("{} inside of the {looked_at} that were looked at", counted(count)),
    }
    return Ok(());
}

/// Give a packed part the content of another file, which it mostly is itself after somebody changed it.
pub(super) fn repack(mut given: Given) -> Result<(), AppError>
{
    let mut open = super::file(&mut given)?;
    let content = PathBuf::from(given.word("the file with the new content")?);
    given.nothing_more()?;
    let at = given.parsed("--at", parse_place)?.ok_or_else(|| return usage_error("--at says where the packed part begins; `hex files` lists them"))?;
    let lengths = repack_part(&mut open, at, ByteFile::open(&content)?.held_bytes()?)?;
    println!("{}", told_lengths(&lengths));
    return finish(&given, open, &format!("hex repack {at:#x} from {}", content.display()));
}

pub(super) fn files(mut given: Given) -> Result<(), AppError>
{
    if given.has("--mods")
    {
        given.nothing_more()?;
        return files_of_many(&given, None);
    }
    let path = PathBuf::from(given.word("file")?);
    given.nothing_more()?;
    if path.is_dir()
    {
        return files_of_many(&given, Some(&path));
    }
    let open = ByteFile::open(&path)?;
    let from = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let (found, written) = files_in(&given, &open, &from)?;
    if given.is_json()
    {
        return print_json_report(&json_of(&found, &written));
    }
    print_rows(&found);
    match given.value("--files")
    {
        Some(folder) => println!("{} written to {folder}", counted(written.len())),
        None if found.is_empty() => println!("no file of a known kind stands in it"),
        None => println!("{}; --files <folder> takes them out", counted(found.len())),
    }
    return Ok(());
}
