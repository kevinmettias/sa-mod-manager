//! Tests for the per-mod flags that mark the winner and loser of a conflict.

use super::super::{build_content_index, per_mod_flags};
use super::EXPECTED_HANDLING_FILE_COUNT;
use crate::prelude::*;
use super::*;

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
    assert!(late_flags.categories.contains(&ContentCategory::Data));
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}
