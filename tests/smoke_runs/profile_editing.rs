//! Profile edits a run applies: line and key patches, their per-section preview, and launch arguments.

use std::fs;
use super::*;

#[test]
fn profile_line_patches_apply_after_copy_and_cleanup_restores()
{
    let root = temp_root("line-patch");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let folder_loader = root.join("modloader");
    fs::create_dir_all(&folder_loader).expect("create modloader");
    fs::write(
        folder_loader.join("modloader.ini"),
        b"[Folder.Config]\nProfile = Default\n",
    )
    .expect("write ini");
    fs::create_dir_all(root.join("data")).expect("create data");
    let target = root.join("data").join("settings.ini");
    let original = b"[health]\nmax=100\narmor=100\n";
    fs::write(&target, original).expect("write target");

    run(&root, &["init", "--game", &root.display().to_string()]);
    run(
        &root,
        &["profile-new", "patched", "--game", &root.display().to_string()],
    );
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "replace-line",
            "--match",
            "max=",
            "--line",
            "max=999",
            "--game",
            &root.display().to_string(),
        ],
    );
    // A hand-written key patch may spell the key/section in another case; the
    // file's own spelling is replaced, not duplicated.
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "set-key",
            "--key",
            "ARMOR",
            "--value",
            "50",
            "--section",
            "HEALTH",
            "--game",
            &root.display().to_string(),
        ],
    );
    let listed = run(
        &root,
        &[
            "profile-patches",
            "patched",
            "--game",
            &root.display().to_string(),
        ],
    );
    assert!(String::from_utf8_lossy(&listed.stdout).contains("max=999"));

    run(
        &root,
        &[
            "prepare-run",
            "patched",
            "--game",
            &root.display().to_string(),
        ],
    );
    let patched = fs::read_to_string(&target).expect("read patched file");
    assert_eq!(
        patched,
        "[health]\nmax=999\narmor=50\n",
        "the case-insensitive key patch edits the existing line"
    );

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    let restored = fs::read(&target).expect("read restored file");
    assert_eq!(restored, original, "cleanup restores the pre-run bytes");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn profile_patch_preview_counts_each_section_separately()
{
    // Both sections set `q`; the preview must report two changes, not let
    // identical line text in another section collapse them into one.
    let root = temp_root("patch-preview-sections");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    fs::create_dir_all(root.join("data")).expect("create data");
    let target = root.join("data").join("settings.ini");
    fs::write(&target, "[A]\nq=0\n[B]\nq=0\n").expect("write target");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "p", "--game", &game]);
    for section in profile_patch_preview_counts_each_section_separately_cases()
    {
        run(
            &root,
            &[
                "profile-patch",
                "p",
                "data/settings.ini",
                "--op",
                "set-key",
                "--key",
                "q",
                "--value",
                "2",
                "--section",
                section,
                "--game",
                &game,
            ],
        );
    }
    let preview = run(
        &root,
        &[
            "profile-patches",
            "p",
            "--preview",
            "data/settings.ini",
            "--game",
            &game,
        ],
    );
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("would add or change (2 line(s))"), "{text}");
    assert!(text.contains("would remove (2 line(s))"), "{text}");
    assert_eq!(text.matches("+ L").count(), 2, "{text}");
    assert_eq!(text.matches("- L").count(), 2, "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `profile_patch_preview_counts_each_section_separately`, declared apart from the logic that reads them.
pub(super) fn profile_patch_preview_counts_each_section_separately_cases() -> Vec<&'static str>
{
    return vec!["A", "B"];
}

#[test]
fn launch_arguments_end_where_the_game_option_follows_them()
{
    // Every command takes `--game <path>` at the end; `profile-args` took
    // everything after the profile name as a launch argument, so
    // `profile-args racing -windowed --game <path>` gave the game
    // `--game <path>` as arguments and edited the profile of whatever game
    // was the default. `--` still passes what follows verbatim.
    let root = temp_root("profile_args_game");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "racing", "--game", &game]);
    let read_args = || {
        let path = root.join(".sa-mod-manager").join("profiles").join("racing.json");
        let profile: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).expect("read profile")).expect("parse profile");
        return profile.get("launch_args").cloned().unwrap_or_default();
    };

    run(&root, &["profile-args", "racing", "-windowed", "-fps", "60", "--game", &game]);
    assert_eq!(read_args(), serde_json::json!(["-windowed", "-fps", "60"]));

    run(&root, &["profile-args", "--game", &game, "racing", "--", "-windowed", "--game", "x"]);
    assert_eq!(read_args(), serde_json::json!(["-windowed", "--game", "x"]), "after `--` every word is the game's");
    fs::remove_dir_all(&root).expect("remove fixture");
}
