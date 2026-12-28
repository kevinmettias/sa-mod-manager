//! Tests for the per-mod flags that mark the winner and loser of a conflict.

use super::super::{build_content_index, per_mod_flags};
use super::EXPECTED_HANDLING_FILE_COUNT;
use crate::prelude::*;
use super::*;

#[test]
fn the_kind_with_most_files_of_a_mod_comes_first()
{
    let base = env::temp_dir().join(format!("sa-mod-manager-kinds-{}-{}", std::process::id(), unix_now()));
    for file in ["a.cfg", "one.ogg", "two.ogg"]
    {
        write_file(&base.join("p").join(file), file);
    }
    let mods = [IndexedMod {
        id: "pack".to_string(),
        skip_files: Vec::new(),
        source_root: base.clone(),
        roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: ".", kind: "direct" })],
    }];
    let flags = per_mod_flags(&build_content_index(Path::new("no-known-game"), &mods));
    let pack = flags.get("pack").expect("the mod brings files");
    let kinds: Vec<(&str, usize)> = pack.kinds.iter().map(|(category, files)| return (category.id(), *files)).collect();
    assert_eq!(kinds, [("audio", 2), ("data", 1)]);
    fs::remove_dir_all(&base).expect("the folder of this test goes");
}

#[test]
fn a_file_the_loader_reads_counts_as_what_it_is_and_stays_under_the_loader()
{
    let base = env::temp_dir().join(format!("sa-mod-manager-inside-{}-{}", std::process::id(), unix_now()));
    for file in ["car.dff", "car.txd", "wheel.txd", "strange.zzz"]
    {
        write_file(&base.join("p").join(file), file);
    }
    let mods = [IndexedMod {
        id: "pack".to_string(),
        skip_files: Vec::new(),
        source_root: base.clone(),
        roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "loader/pack", kind: "modloader" })],
    }];
    let index = build_content_index(Path::new("no-known-game"), &mods);
    let flags = per_mod_flags(&index);
    let pack = flags.get("pack").expect("the mod brings files");
    let kinds: Vec<(&str, usize)> = pack.kinds.iter().map(|(kind, files)| return (kind.id(), *files)).collect();
    assert_eq!(kinds, [("textures", 2), ("models", 1), ("modloader", 1)]);
    let listed: Vec<&str> = pack.categories.iter().map(ContentCategory::id).collect();
    assert_eq!(listed, ["modloader"], "the Content page lists them under the loader");
    for id in ["modloader", "textures"]
    {
        assert!(pack.brings(&ContentCategory::parse(id).expect("a category id")), "{id} finds the mod");
    }
    fs::remove_dir_all(&base).expect("the folder of this test goes");
}

#[test]
fn a_file_no_install_root_takes_stays_in_the_library()
{
    let base = env::temp_dir().join(format!("sa-mod-manager-kept-{}-{}", std::process::id(), unix_now()));
    for file in ["readme.txt", "p/car.txd", "p/sub/engine.ogg", "p/later.bak", "off/other.ogg"]
    {
        write_file(&base.join(file), "four");
    }
    let kept = IndexedMod {
        id: "pack".to_string(),
        skip_files: vec!["*.bak".to_string()],
        source_root: base.clone(),
        roots: vec![install_root_fixture(TestInstallRoot { source: "P", target: "loader/pack", kind: "modloader" })],
    };
    let files = super::super::files_of_mod(Path::new("no-known-game"), &kept).expect("the folder can be read");
    let mut told: Vec<(&str, Option<&str>, u64)> =
        files.iter().map(|file| return (file.path.as_str(), file.kind.as_ref().map(ContentCategory::id), file.bytes)).collect();
    told.sort_unstable();
    let expected = [
        ("off/other.ogg", None, 4), ("p/car.txd", Some("textures"), 4), ("p/later.bak", None, 4),
        ("p/sub/engine.ogg", Some("audio"), 4), ("readme.txt", None, 4),
    ];
    assert_eq!(told, expected);
    fs::remove_dir_all(&base).expect("the folder of this test goes");
}

#[test]
fn per_mod_flags_mark_winner_and_loser_of_a_conflict()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-flags-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let early = base.join("early");
    let late = base.join("late");
    write_file(&early.join("p").join("handling.cfg"), "e");
    write_file(&early.join("p").join("solo.dat"), "e");
    write_file(&late.join("p").join("handling.cfg"), "l");

    let mods = vec![
        IndexedMod {
            id: "early".to_string(),
            skip_files: Vec::new(),
            source_root: early.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
        },
        IndexedMod {
            id: "late".to_string(),
            skip_files: Vec::new(),
            source_root: late.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
        },
    ];
    let index = build_content_index(Path::new("no-known-game"), &mods);
    let flags = per_mod_flags(&index);

    let early_flags = flags.get("early").expect("the test fixture is created before this assertion reads it");
    assert!(early_flags.overwritten, "early loses handling.cfg");
    assert!(!early_flags.overwrites_others);
    assert_eq!(early_flags.file_count, EXPECTED_HANDLING_FILE_COUNT);

    let late_flags = flags.get("late").expect("the test fixture is created before this assertion reads it");
    assert!(late_flags.overwrites_others, "late wins handling.cfg");
    assert!(!late_flags.overwritten);
    assert!(late_flags.brings(&ContentCategory::Data));
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}
