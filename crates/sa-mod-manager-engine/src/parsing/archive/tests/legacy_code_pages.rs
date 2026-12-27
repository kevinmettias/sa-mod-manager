//! Tests that text and entry names written in a legacy Windows code page read as what they stand for.

use zip::write::SimpleFileOptions;
use crate::prelude::FixtureValue;
use super::super::{extract_archive_to_directory, list_archive_entries_native, read_package_text_file};
use crate::prelude::*;
use super::*;

#[test]
fn a_russian_readme_saved_in_windows_1251_reads_as_russian()
{
    // Russian modders save readmes from Notepad in Windows-1251. Every
    // legacy readme was read as Windows-1252, so `Установка` reached the
    // analysis and the readme view as `Óñòàíîâêà`. A Western readme with
    // an accented letter here and there still reads as Windows-1252.
    let root = test_root("readme_cp1251");
    let package = root.join("package");
    fs::create_dir_all(&package).fixture("create the package folder");
    let russian = "Установка: скопируйте папку «Машина» в modloader.";
    fs::write(package.join("readme.txt"), to_windows_1251(russian)).fixture("write the readme");
    let german = [b"Gr".as_slice(), &[GERMAN_SMALL_O_UMLAUT, GERMAN_SHARP_S], b"e: kopiere den Ordner."].concat();
    fs::write(package.join("liesmich.txt"), &german).fixture("write the German readme");

    let read = read_package_text_file(&package, "readme.txt", SAMPLE_READ_LIMIT).fixture("read the readme");
    assert_eq!(read.as_deref(), Some(russian));
    let read = read_package_text_file(&package, "liesmich.txt", SAMPLE_READ_LIMIT).fixture("read the German readme");
    assert_eq!(read.as_deref(), Some("Größe: kopiere den Ordner."));
    remove_directory_if_exists(&root).fixture("remove the fixture");
}

/// `text` in Windows-1251, for the ASCII and Russian letters and the
/// guillemets the fixture uses.
pub(super) fn to_windows_1251(text: &str) -> Vec<u8>
{
    return text
        .chars()
        .map(|character| match character
        {
            'А'..='я' => u8::try_from(u32::from(character).saturating_sub(u32::from('А')).saturating_add(CP1251_CAPITAL_A)).fixture("a Russian letter"),
            '«' => CP1251_LEFT_GUILLEMET,
            '»' => CP1251_RIGHT_GUILLEMET,
            _ => u8::try_from(character).fixture("an ASCII character"),
        })
        .collect();
}

/// Where Windows-1251 puts `А`; the Russian alphabet follows in order.
pub(super) const CP1251_CAPITAL_A: u32 = 0xC0;

pub(super) const CP1251_LEFT_GUILLEMET: u8 = 0xAB;

pub(super) const CP1251_RIGHT_GUILLEMET: u8 = 0xBB;

/// `ö` and `ß` in Windows-1252.
pub(super) const GERMAN_SMALL_O_UMLAUT: u8 = 0xF6;

pub(super) const GERMAN_SHARP_S: u8 = 0xDF;

#[test]
fn a_zip_name_without_the_utf8_flag_extracts_under_the_name_it_stands_for()
{
    // Linux's zip and macOS's Archive Utility store UTF-8 names without
    // the UTF-8 flag. The zip reader decodes every unflagged name as
    // CP437, so `Машина/` was listed, extracted and installed as
    // `╨£╨░╤ê╨╕╨╜╨░/`, and a readme naming the folder never matched it.
    let root = test_root("zip_unflagged_names");
    let package = root.join("names.zip");
    let name = "Машина/Инструкция.txt";
    write_zip_with_raw_names(&package, &[(name.as_bytes(), "readme")]);

    let entries = list_archive_entries_native(&package)
        .fixture("list the zip")
        .fixture("the native reader lists it");
    let listed: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert!(listed.contains(&name), "listed as written: {listed:?}");
    let read = read_package_text_file(&package, name, SMALL_TEXT_LIMIT).fixture("read the entry");
    assert_eq!(read.as_deref(), Some("readme"), "the listed name reads the entry");
    let target = root.join("out");
    extract_archive_to_directory(&package, &target).fixture("extract the zip");
    let extracted = fs::read_to_string(target.join("Машина").join("Инструкция.txt"))
        .fixture("the entry extracts under its own name");
    assert_eq!(extracted, "readme");
    remove_directory_if_exists(&root).fixture("remove the fixture");
}

/// Write a zip whose entry names are `raw` bytes with the UTF-8 flag clear,
/// as an archiver that does not mark its encoding writes them: the names
/// are written as same-length ASCII placeholders, then replaced in place.
pub(super) fn write_zip_with_raw_names(path: &Path, entries: &[(&[u8], &str)])
{
    let placeholders: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(index, (raw, _content))| format!("p{index:02}{}", "x".repeat(raw.len().saturating_sub(PLACEHOLDER_PREFIX_LENGTH))))
        .collect();
    let file = fs::File::create(path).fixture("create the zip");
    let mut zip = zip::ZipWriter::new(file);
    for ((_raw, content), placeholder) in entries.iter().zip(&placeholders)
    {
        zip.start_file(placeholder.as_str(), SimpleFileOptions::default()).fixture("start an entry");
        zip.write_all(content.as_bytes()).fixture("write an entry");
    }
    zip.finish().fixture("finish the zip");
    let mut bytes = fs::read(path).fixture("read the zip");
    for ((raw, _content), placeholder) in entries.iter().zip(&placeholders)
    {
        let needle = placeholder.as_bytes();
        let mut start = 0;
        while let Some(offset) = bytes
            .get(start..)
            .and_then(|rest| rest.windows(needle.len()).position(|window| window == needle))
        {
            let at = start.saturating_add(offset);
            bytes.splice(at..at.saturating_add(needle.len()), raw.iter().copied());
            start = at.saturating_add(raw.len());
        }
    }
    fs::write(path, bytes).fixture("write the renamed zip");
}

/// `p00`: the part of a placeholder name that numbers it.
pub(super) const PLACEHOLDER_PREFIX_LENGTH: usize = 3;

/// Enough bytes to read the fixture's short text entries whole.
pub(super) const SMALL_TEXT_LIMIT: usize = 64;
