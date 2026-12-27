//! Tests for building the content index: target mapping, folded spellings, conflicts and skipped runtime saves.

use crate::prelude::FixtureValue;
use super::super::{build_content_index, per_mod_flags};
use crate::prelude::*;
use super::*;

/// Fixture values: the content index under judgment is what these name.
pub(super) const SAMPLE_PROVIDER_COUNT: usize = 3;

#[test]
fn single_file_roots_index_their_file_names()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-single-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let a = base.join("a");
    let b = base.join("b");
    write_file(&a.join("EarShot.dll"), "a");
    write_file(&b.join("d3d9.dll"), "b");
    let mods = vec![
        IndexedMod {
            id: "a".to_string(),
            skip_files: Vec::new(),
            source_root: a.clone(),
            roots: vec![install_root_fixture(TestInstallRoot {
                source: "EarShot.dll",
                target: ".",
                kind: "direct",
            })],
        },
        IndexedMod {
            id: "b".to_string(),
            skip_files: Vec::new(),
            source_root: b.clone(),
            roots: vec![install_root_fixture(TestInstallRoot {
                source: "d3d9.dll",
                target: ".",
                kind: "direct",
            })],
        },
    ];

    let index = build_content_index(Path::new("no-known-game"), &mods);
    // Two different single-file roots at the game root are distinct targets,
    // never one empty path shared by both.
    assert!(!index.entries.iter().any(|entry| entry.target.is_empty()));
    assert!(index.entries.iter().any(|entry| entry.target == "EarShot.dll"));
    assert!(index.entries.iter().any(|entry| entry.target == "d3d9.dll"));
    assert!(!index
        .entries
        .iter()
        .any(|entry| entry.providers.len() > 1));
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn spellings_of_one_target_folder_index_as_one_target()
{
    // The run resolves `./data`, `data/` and `data//` to the game's data
    // folder, but the index kept them as written: three mods writing
    // data/handling.cfg showed three targets and no conflict.
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-spelling-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let mods: Vec<IndexedMod> = [("plain", "data"), ("dotted", "./data"), ("doubled", "data//")]
        .into_iter()
        .map(|(id, target)| {
            let source_root = base.join(id);
            write_file(&source_root.join("payload").join("handling.cfg"), id);
            return IndexedMod {
                id: id.to_string(),
                skip_files: Vec::new(),
                source_root,
                roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target, kind: "direct" })],
            };
        })
        .collect();

    let index = build_content_index(Path::new("no-known-game"), &mods);

    assert_eq!(index.entries.len(), 1, "{:?}", index.entries);
    let entry = index.entries.first().expect("the shared entry");
    assert_eq!(entry.target, "data/handling.cfg");
    assert_eq!(entry.providers.len(), SAMPLE_PROVIDER_COUNT);
    fs::remove_dir_all(&base).expect("remove fixture");
}

#[test]
fn later_mod_wins_a_conflicting_target_and_is_flagged()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let early = base.join("early");
    let late = base.join("late");
    write_file(&early.join("payload").join("handling.cfg"), "early");
    write_file(&late.join("payload").join("handling.cfg"), "late");

    let mods = vec![
        IndexedMod {
            id: "early".to_string(),
            skip_files: Vec::new(),
            source_root: early.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
        },
        IndexedMod {
            id: "late".to_string(),
            skip_files: Vec::new(),
            source_root: late.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
        },
    ];

    let index = build_content_index(Path::new("no-known-game"), &mods);
    assert_eq!(index.entries.len(), 1);
    let entry = index.entries.first().expect("the shared entry");
    assert_eq!(entry.target, "data/handling.cfg");
    assert_eq!(entry.category, ContentCategory::Data);
    assert_eq!(entry.providers, vec!["early", "late"]);
    assert_eq!(entry.winner(), "late");
    assert!(entry.is_conflict());
    assert_eq!(index.conflict_count(), 1);
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn case_variant_targets_are_one_conflict()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-case-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let a = base.join("a");
    let b = base.join("b");
    write_file(&a.join("Data").join("Thing.cfg"), "a");
    write_file(&b.join("data").join("thing.cfg"), "b");
    let mods = vec![
        IndexedMod {
            id: "a".to_string(),
            skip_files: Vec::new(),
            source_root: a.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "Data", target: ".", kind: "direct" })],
        },
        IndexedMod {
            id: "b".to_string(),
            skip_files: Vec::new(),
            source_root: b.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
        },
    ];
    let index = build_content_index(Path::new("no-known-game"), &mods);
    assert_eq!(
        index.conflict_count(),
        1,
        "Windows paths differing only by case name the same file"
    );
    assert_eq!(
        index.entries.first().expect("the conflicting entry").providers,
        vec!["a".to_string(), "b".to_string()]
    );
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn cleo_saves_are_excluded_from_the_content_index()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-cleo-saves-index-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let a = base.join("a");
    let b = base.join("b");
    // Two mods both ship the same CLEO save file — normally a conflict.
    write_file(&a.join("s").join("slot1.sav"), "a");
    write_file(&b.join("s").join("slot1.sav"), "b");

    let mods = vec![
        IndexedMod {
            id: "a".to_string(),
            skip_files: Vec::new(),
            source_root: a.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
        },
        IndexedMod {
            id: "b".to_string(),
            skip_files: Vec::new(),
            source_root: b.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
        },
    ];

    let index = build_content_index(Path::new("no-known-game"), &mods);
    assert!(
        index.entries.is_empty(),
        "CLEO save data is user data and must not be indexed"
    );
    assert_eq!(index.conflict_count(), 0, "save data is never a conflict");
    assert!(
        per_mod_flags(&index).is_empty(),
        "no mod is flagged for saves"
    );
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}

pub(super) const MOD_COUNT: usize = 120;

pub(super) const FILES_PER_MOD: usize = 6;

#[test]
fn a_large_library_indexes_every_target_and_keeps_the_last_provider()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-large-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let mut mods = Vec::new();
    for index in 0..MOD_COUNT
    {
        let source = base.join(format!("mod{index:03}"));
        for file in 0..FILES_PER_MOD
        {
            write_file(
                &source.join("unique").join(format!("{index}-{file}.cfg")),
                "unique",
            );
        }
        write_file(&source.join("data").join("shared.cfg"), "shared");
        mods.push(IndexedMod {
            id: format!("mod{index:03}"),
            skip_files: Vec::new(),
            source_root: source,
            roots: vec![install_root_fixture(TestInstallRoot {
                source: ".",
                target: ".",
                kind: "direct",
            })],
        });
    }
    let index = build_content_index(Path::new("no-known-game"), &mods);
    assert_eq!(index.entries.len(), MOD_COUNT * FILES_PER_MOD + 1);
    let shared = index
        .entries
        .iter()
        .find(|entry| entry.target.ends_with("shared.cfg"))
        .fixture("the shared target is indexed");
    assert_eq!(shared.providers.len(), MOD_COUNT);
    assert_eq!(
        shared.providers.last().fixture("providers are listed").as_str(),
        format!("mod{:03}", MOD_COUNT - 1)
    );
    fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn targets_differing_only_in_non_ascii_case_are_one_conflict()
{
    // NTFS folds case beyond ASCII, so `Äpfel.txt` and `äpfel.txt` are one
    // file: a run copies both mods there and the later one wins, as its
    // destination key (Unicode lowercase) says. The index folded only
    // ASCII and listed two unrelated files, hiding the conflict.
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-unicode-case-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let a = base.join("a");
    let b = base.join("b");
    write_file(&a.join("data").join("\u{c4}pfel.txt"), "a");
    write_file(&b.join("data").join("\u{e4}pfel.txt"), "b");
    let mods: Vec<IndexedMod> = [("a", &a), ("b", &b)]
        .into_iter()
        .map(|(id, source)| IndexedMod {
            id: id.to_string(),
            skip_files: Vec::new(),
            source_root: source.clone(),
            roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
        })
        .collect();

    let index = build_content_index(Path::new("no-known-game"), &mods);

    assert_eq!(index.conflict_count(), 1, "one file under two spellings");
    assert_eq!(
        index.entries.first().fixture("the file under two spellings").providers,
        vec!["a".to_string(), "b".to_string()]
    );
    fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
}
