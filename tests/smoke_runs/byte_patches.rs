//! Edits of bytes that a profile keeps: they are in the game's files during a run, and gone after it.

use std::fs;
use super::*;

/// A program of the game with something in it that can be found again.
fn program() -> Vec<u8>
{
    let mut bytes: Vec<u8> = (0_u32..3000).map(|at| return u8::try_from(at.wrapping_mul(at) % 251).expect("a byte")).collect();
    bytes[2000..2008].copy_from_slice(&[0x8B, 0x45, 0x10, 0x89, 0x5E, 0x74, 0x0A, 0xC3]);
    return bytes;
}

#[test]
fn an_edit_of_a_program_is_there_for_the_run_and_the_file_is_put_back()
{
    let root = temp_root("byte-patch");
    let target = root.join("gta_sa.exe");
    fs::write(&target, program()).expect("the program");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "p", "--game", &game]);
    run(&root, &["profile-patch", "p", "gta_sa.exe", "--op", "replace-bytes", "--match", "5E 74 ?? C3", "--with", "?? EB ?? ??", "--game", &game]);
    assert_eq!(fs::read(&target).expect("read"), program(), "only the profile is changed");

    let shown = run(&root, &["profile-patches", "p", "--preview", "gta_sa.exe", "--json", "--game", &game]);
    let shown: serde_json::Value = serde_json::from_slice(&shown.stdout).expect("a JSON document");
    assert_eq!(shown["bytes"], serde_json::json!([{ "at": 2004, "before": "5E 74 0A C3", "after": "5E EB 0A C3" }]));

    run(&root, &["prepare-run", "p", "--game", &game]);
    let mut patched = program();
    patched[2005] = 0xEB;
    assert!(fs::read(&target).expect("read") == patched, "the edit is there for the run");
    let journal = latest_journal(&root);
    run(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);
    assert!(fs::read(&target).expect("read") == program(), "and is gone after it");
}

/// A patch in one of the usual formats becomes edits of the profile, and a changed copy does too.
#[test]
fn a_patch_file_and_a_changed_copy_are_kept_in_a_profile()
{
    let root = temp_root("byte-patch-keep");
    let target = root.join("gta_sa.exe");
    fs::write(&target, program()).expect("the program");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "p", "--game", &game]);
    let mut changed = program();
    changed[100] = changed[100].wrapping_add(1);
    changed[2005] = 0xEB;
    let copy = root.join("changed.bin");
    fs::write(&copy, &changed).expect("the copy");
    let [target_text, copy_text] = [&target, &copy].map(|path| return path.display().to_string());
    let patch = root.join("change.ips").display().to_string();
    run(&root, &["hex", "patch", "make", &target_text, &copy_text, "--out", &patch]);
    let kept = run(&root, &["hex", "patch", "keep", &target_text, &patch, "--profile", "p", "--game", &game]);
    assert!(String::from_utf8_lossy(&kept.stdout).starts_with("2 edits of gta_sa.exe"), "{kept:?}");
    let again = run_failing(&root, &["hex", "patch", "keep", &target_text, &copy_text, "--profile", "p", "--game", &game]);
    assert!(String::from_utf8_lossy(&again.stderr).contains("already"), "the same edits are kept once");

    run(&root, &["prepare-run", "p", "--game", &game]);
    assert!(fs::read(&target).expect("read") == changed);
    let journal = latest_journal(&root);
    run(&root, &["cleanup-run", &journal.display().to_string(), "--game", &game]);
    assert!(fs::read(&target).expect("read") == program());

    // A file that is another one is no place for an edit.
    fs::write(&target, vec![7_u8; 3000]).expect("another program");
    run(&root, &["prepare-run", "p", "--game", &game]);
    assert!(fs::read(&target).expect("read") == vec![7_u8; 3000], "nothing is written where the bytes are others");
}
