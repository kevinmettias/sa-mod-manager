//! Commands that refuse `--dry-run` where they cannot preview, writing nothing.

use std::fs;
use super::*;

/// The two dry-run edits that must be refused rather than applied.
const SAMPLE_DRY_RUN_EDITS: [&[&str]; 2] =
    [&["--rule", "high_mod", "low_mod"], &["--apply"]];

#[test]
fn a_load_order_dry_run_without_an_import_list_writes_nothing()
{
    // `--dry-run` previews an `--import-list`. Given with `--rule` or
    // `--apply` it was accepted and ignored: the command wrote the rule or the
    // solved order while the user had asked for a dry run.
    let root = temp_root("order-dry-run");
    write_two_mod_profile(&root, "dry", "low_mod", "high_mod");
    let game = root.to_str().expect("fixture path");
    let profile = root.join(".sa-mod-manager").join("profiles").join("dry.json");
    let before = fs::read(&profile).expect("read profile");

    for edit in SAMPLE_DRY_RUN_EDITS
    {
        let mut args = vec!["load-order", "dry", "--game", game];
        args.extend_from_slice(edit);
        args.push("--dry-run");
        let output = run_failing(&root, &args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
        assert_eq!(fs::read(&profile).expect("read profile"), before, "{edit:?} with --dry-run writes nothing");
    }
}

#[test]
fn a_save_set_dry_run_outside_gc_writes_nothing()
{
    // Only `saves set gc` previews. Every other subcommand took `--dry-run`
    // and ignored it: `saves set create x --empty --dry-run` created the set.
    let root = temp_root("save-set-dry-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.to_str().expect("fixture path");

    let output = run_failing(&root, &["saves", "set", "create", "probe", "--empty", "--dry-run", "--game", game]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
    assert!(
        !root.join(".sa-mod-manager").join("save-sets").join("probe").exists(),
        "a dry run creates no save set"
    );
}

#[test]
fn an_emulator_register_dry_run_registers_nothing()
{
    // Only `emulator launch` previews. `register` took --dry-run and ignored
    // it, replacing any profile registered under the same id.
    let root = temp_root("emulator-dry-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let emulator = root.join("emulator.exe");
    fs::write(&emulator, b"exe").expect("write emulator");
    let game = root.to_str().expect("fixture path");
    let register = [
        "emulator", "register", "--id", "probe", "--core", "pcsx2",
        "--executable", emulator.to_str().expect("emulator path"), "--dry-run", "--game", game,
    ];

    let output = run_failing(&root, &register);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
    let status = run(&root, &["emulator", "status", "--json", "--game", game]);
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).expect("parse status");
    assert_eq!(status.get("profiles"), Some(&serde_json::json!([])), "a dry run registers nothing");
}
