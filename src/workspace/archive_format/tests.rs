//! Tests of the shipped packages' own archive plugins, on archives made here.
//! What the host refuses of a plugin is tested where archives are edited: an
//! install, a run and an environment build.

use super::*;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

const SECTOR: usize = 2048;

/// A `VER2` archive: a directory sector, then each file in its own sectors.
fn sector_archive(files: &[(&str, &[u8])]) -> Vec<u8>
{
    let mut directory = b"VER2".to_vec();
    directory.extend(u32::try_from(files.len()).fixture("a count").to_le_bytes());
    let mut contents: Vec<u8> = Vec::new();
    for (name, bytes) in files
    {
        let sector = contents.len().div_ceil(SECTOR).saturating_add(1);
        let sectors = bytes.len().div_ceil(SECTOR);
        directory.extend(u32::try_from(sector).fixture("a sector").to_le_bytes());
        directory.extend(u32::try_from(sectors).fixture("a size").to_le_bytes());
        let mut field = name.as_bytes().to_vec();
        field.resize(24, 0);
        directory.extend(field);
        contents.extend_from_slice(bytes);
        contents.resize(contents.len().next_multiple_of(SECTOR), 0);
    }
    directory.resize(SECTOR, 0);
    directory.extend(contents);
    return directory;
}

/// The files of a `VER2` archive, read here and not by the plugin. An entry
/// has two size fields, of which one is zero.
fn files_of(archive: &[u8]) -> BTreeMap<String, Vec<u8>>
{
    let (header, directory) = archive.split_at_checked(8).fixture("a header");
    let sectors = archive.chunks(SECTOR);
    let mut files = BTreeMap::new();
    for entry in directory.chunks_exact(32).take(number_at(header, 4))
    {
        let sizes = number_at(entry, 4);
        let bytes = sectors
            .clone()
            .skip(number_at(entry, 0))
            .take((sizes & 0xFFFF).max(sizes >> 16))
            .collect::<Vec<_>>()
            .concat();
        let name = entry.iter().skip(8).copied().take_while(|byte| return *byte != 0).collect();
        files.insert(String::from_utf8(name).fixture("a plain name"), bytes);
    }
    return files;
}

fn number_at(bytes: &[u8], at: usize) -> usize
{
    let field = bytes.get(at..).and_then(|rest| return rest.first_chunk::<4>()).fixture("four bytes");
    return usize::try_from(u32::from_le_bytes(*field)).fixture("a number");
}

fn padded(bytes: &[u8]) -> Vec<u8>
{
    let mut padded = bytes.to_vec();
    padded.resize(bytes.len().next_multiple_of(SECTOR), 0);
    return padded;
}

/// An install of a shipped game, known by its executable, with its plugins.
fn shipped_game(name: &str, executable: &str) -> (PathBuf, PluginsSpec)
{
    let root = test_fixture_root(name);
    fs::write(root.join(executable), b"exe").fixture("write the executable");
    let plugins = crate::game::GameContext::resolve(&root).plugins_spec().cloned().fixture("the game's plugins");
    return (root, plugins);
}

#[test]
fn a_shipped_plugin_replaces_and_adds_entries_and_keeps_every_other_byte()
{
    let (root, plugins) = shipped_game("archive-format-shipped", "gta_sa.exe");
    let archive = root.join("cars.img");
    let original = sector_archive(&[
        ("one.dff", &[0x11; 3000]),
        ("two.txd", &[0x22; 2048]),
        ("three.col", &[0x33; 10]),
    ]);
    fs::write(&archive, &original).fixture("write the archive");
    let before = files_of(&original);

    for (entry, size) in [("two.txd", 700), ("two.txd", 2048), ("TWO.txd", 9000), ("four.dff", 2500)]
    {
        let payload_bytes: Vec<u8> = (0..size).map(|index| return (index % 251) as u8).collect();
        let payload = root.join("payload.bin");
        fs::write(&payload, &payload_bytes).fixture("write the payload");
        let staged = root.join("cars.img.sa-tmp");

        write_edited_archive(&plugins, &archive, &[ArchiveEdit { entry, payload: &payload }], &staged)
            .fixture("edit the archive");

        let mut expected = before.clone();
        let known = before.keys().find(|name| return name.eq_ignore_ascii_case(entry));
        expected.insert(known.map_or(entry.to_string(), Clone::clone), padded(&payload_bytes));
        assert_eq!(files_of(&fs::read(&staged).fixture("read the result")), expected, "{entry} of {size} bytes");
        assert_eq!(fs::read(&archive).fixture("read the archive"), original, "the archive is only read");
        fs::remove_file(&staged).fixture("remove the result");
    }
    remove_fixture_tree(&root);
}

#[test]
fn many_files_go_into_an_archive_in_one_write_and_the_copy_may_lie_elsewhere()
{
    const FILES: usize = 40;
    let (root, plugins) = shipped_game("archive-format-many", "gta_sa.exe");
    let archive = root.join("cars.img");
    let original = sector_archive(&[("one.dff", &[0x11; 3000]), ("two.txd", &[0x22; 2048])]);
    fs::write(&archive, &original).fixture("write the archive");
    let names: Vec<String> = (0..FILES).map(|index| return format!("car{index}.dff")).collect();
    let payloads: Vec<PathBuf> = names.iter().map(|name| return root.join(name)).collect();
    let mut expected = files_of(&original);
    let sizes = (1u8..).zip((700usize..).step_by(300));
    for ((name, payload), (fill, size)) in names.iter().zip(&payloads).zip(sizes)
    {
        let bytes = vec![fill; size];
        fs::write(payload, &bytes).fixture("write a payload");
        expected.insert(name.clone(), padded(&bytes));
    }
    // An entry named twice holds the later file, however it is spelled.
    let last = payloads.last().fixture("a last file");
    expected.insert("one.dff".to_string(), padded(&fs::read(last).fixture("read the last file")));
    let first = payloads.first().fixture("a first file");
    let mut edits = vec![ArchiveEdit { entry: "one.dff", payload: first }];
    edits.extend(names.iter().zip(&payloads).map(|(entry, payload)| return ArchiveEdit { entry, payload }));
    edits.push(ArchiveEdit { entry: "ONE.dff", payload: last });
    let elsewhere = root.join("state").join("copies");
    fs::create_dir_all(&elsewhere).fixture("create another folder");
    let staged = elsewhere.join("cars.img");

    write_edited_archive(&plugins, &archive, &edits, &staged).fixture("edit the archive");

    assert_eq!(files_of(&fs::read(&staged).fixture("read the result")), expected);
    assert_eq!(fs::read(&archive).fixture("read the archive"), original);
    remove_fixture_tree(&root);
}

#[test]
fn each_shipped_plugin_refuses_the_archives_it_cannot_write_and_says_why()
{
    // An RPF version 7 header whose table of contents is encrypted.
    let mut encrypted = b"7FPR".to_vec();
    for field in [1u32, 16, 0x0FEF_FFFF]
    {
        encrypted.extend(field.to_le_bytes());
    }
    // A packfile header flagged as condensed, of the version each game reads.
    let condensed = |version: u8| {
        let mut header = 0x5189_0ACEu32.to_le_bytes().to_vec();
        header.push(version);
        header.resize(0x14C, 0);
        header.push(2);
        header.resize(0x16C, 0);
        header.resize(0x170, 0xFF);
        header.resize(2048, 0);
        return header;
    };
    for (executable, file, bytes, reason) in [
        ("GTA5.exe", "mods.rpf", encrypted.clone(), "encrypted"),
        ("GTAIV.exe", "mods.rpf", encrypted, "encrypted"),
        ("SR2_pc.exe", "chunks.vpp_pc", condensed(4), "condensed"),
        ("SaintsRowTheThird.exe", "chunks.vpp_pc", condensed(4), "condensed"),
    ]
    {
        let (root, plugins) = shipped_game("archive-format-refused", executable);
        let archive = root.join(file);
        fs::write(&archive, &bytes).fixture("write the archive");
        let payload = root.join("payload.bin");
        fs::write(&payload, b"payload").fixture("write the payload");
        let staged = root.join("staged.sa-tmp");

        let edit = ArchiveEdit { entry: "a.txt", payload: &payload };
        let error = write_edited_archive(&plugins, &archive, &[edit], &staged).expect_err(executable).to_string();

        assert!(error.contains(reason), "{executable}: {error}");
        assert!(!staged.exists());
        remove_fixture_tree(&root);
    }
}
