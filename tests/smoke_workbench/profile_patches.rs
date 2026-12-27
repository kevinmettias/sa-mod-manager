//! Profile key patches set, removed, previewed, exported and imported end to end.

use std::fs;
use super::*;

#[test]
fn profile_key_patches_set_and_remove_keys_end_to_end()
{
    let root = temp_root("key-patch");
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
    let original = b"[health]\nmax=100\narmor=100\n[audio]\nmax=1\n";
    fs::write(&target, original).expect("write target");
    let game = root.display().to_string();

    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "patched", "--game", &game]);
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "set-key",
            "--key",
            "max",
            "--value",
            "777",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "remove-key",
            "--key",
            "armor",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    // The preview applies the same patches in memory and never writes.
    let preview = run(
        &root,
        &[
            "profile-patches",
            "patched",
            "--preview",
            "data/settings.ini",
            "--game",
            &game,
        ],
    );
    let preview_text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview_text.contains("max=777"),
        "preview shows the new value: {preview_text}"
    );
    assert_eq!(
        fs::read(&target).expect("read preview target"),
        original,
        "the preview does not write"
    );

    // Portable patch files carry the same map to another profile.
    let patch_file = root.join("patches.json");
    run(
        &root,
        &[
            "profile-export-patches",
            "patched",
            "--output",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    run(&root, &["profile-new", "imported-patches", "--game", &game]);
    run(
        &root,
        &[
            "profile-import-patches",
            "imported-patches",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    let imported = run(
        &root,
        &["profile-patches", "imported-patches", "--game", &game],
    );
    assert!(String::from_utf8_lossy(&imported.stdout).contains("data/settings.ini"));

    run(&root, &["prepare-run", "patched", "--game", &game]);
    let patched = fs::read_to_string(&target).expect("read patched file");
    assert_eq!(patched, "[health]\nmax=777\n[audio]\nmax=1\n");

    let journal = latest_journal(&root);
    run(
        &root,
        &["cleanup-run", &journal.display().to_string(), "--game", &game],
    );
    assert_eq!(
        fs::read(&target).expect("read restored file"),
        original,
        "cleanup restores the pre-run bytes"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
