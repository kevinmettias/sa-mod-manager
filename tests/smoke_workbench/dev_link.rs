//! Registering a working folder in place as a development mod.

use std::fs;
use super::*;

#[test]
fn dev_link_registers_a_working_folder_in_place()
{
    let root = temp_root("dev-link");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let working = root.join("MyDevMod");
    fs::create_dir_all(working.join("data")).expect("create fixture");
    fs::write(working.join("data").join("handling.cfg"), b"data").expect("write fixture");
    let root_text = root.to_str().expect("path");
    run(&root, &["profile-new", "devp", root_text]);

    let output = run(
        &root,
        &[
            "dev-link",
            working.to_str().expect("path"),
            "--profile",
            "devp",
            "--target",
            "modloader/MyDevMod",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("linked: mydevmod"));
    let state = root.join(".sa-mod-manager");
    assert!(state.join("mods").join("mydevmod").join("mod.json").is_file());
    assert!(
        !state.join("library").join("mydevmod").exists(),
        "dev links never copy into the library"
    );
    let profile = fs::read_to_string(state.join("profiles").join("devp.json"))
        .expect("read profile");
    assert!(profile.contains("\"mydevmod\""), "{profile}");

    // The run plan reads the live folder, so edits are picked up without a
    // re-import.
    fs::write(working.join("data").join("new.cfg"), b"new").expect("write edit");
    let plan = run(
        &root,
        &["plan-run", "devp", "--json", "--game", root_text],
    );
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("modloader/MyDevMod"), "{plan}");
    assert!(
        plan.contains("\"files\": 2"),
        "the plan counts the edited folder's files: {plan}"
    );

    // The development inventory compares the linked counts with the folder now.
    let status = run(
        &root,
        &["dev-status", "devp", "--json", "--game", root_text],
    );
    let status: serde_json::Value =
        serde_json::from_slice(&status.stdout).expect("parse dev status");
    let package = status.get(0).expect("the linked package's status");
    assert_eq!(package["id"], "mydevmod");
    assert_eq!(package["kind"], "dev");
    assert_eq!(package["recorded_files"], 1);
    assert_eq!(package["current_files"], 2);
    assert_eq!(package["in_profile"], true);
    assert_eq!(package["enabled"], true);
    let text = run(&root, &["dev-status", "devp", "--game", root_text]);
    assert!(
        String::from_utf8_lossy(&text.stdout).contains("changed: 1 -> 2 file(s)"),
        "{}",
        String::from_utf8_lossy(&text.stdout)
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
