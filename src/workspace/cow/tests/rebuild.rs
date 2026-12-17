//! Tests that a rebuild keeps the previous environment restorable and carries the player's script saves.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn rebuild_keeps_the_old_environment_in_trash()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let report = rebuild_environment(&root, "p").fixture("rebuild");
    assert!(report.stats.overlay_files >= SAMPLE_OVERLAY_MIN);
    assert!(verify_environment(&root, "p").fixture("verify").ok);
    let trash = state_directory(&root).join("trash");
    assert!(trash.is_dir());
    assert!(fs::read_dir(&trash)
        .fixture("read trash")
        .next()
        .is_some());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_failed_rebuild_never_costs_the_previous_environment()
{
    // A rebuild trashed the deployment folder before building, so one that
    // failed or was stopped part way (a whole copy of the game, minutes long
    // from Steam) left no environment at all. It now keeps the current one
    // in place until the new one is complete. And a failed build once left
    // an empty deployment folder that the next rebuild trashed as a newer
    // "environment" batch, so pruning (keep 1) deleted the real one.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let profile = state_directory(&root).join("profiles").join("p.json");
    let saved = fs::read(&profile).fixture("read profile");
    fs::remove_file(&profile).fixture("make the rebuild fail");
    let _ = rebuild_environment(&root, "p");
    fs::write(&profile, &saved).fixture("restore the profile to judge the status");
    assert!(environment_status(&root, "p").fixture("status").built, "the failed rebuild left it in place");
    assert!(verify_environment(&root, "p").fixture("verify").ok, "whole");
    fs::remove_file(&profile).fixture("as the failure left it");
    // What a build that fails after creating its folder leaves behind.
    let deployment_directory_value_2 = deployment_directory(&root, "p");
    fs::create_dir_all(deployment_directory_value_2).fixture("leftover folder");
    fs::write(&profile, saved).fixture("restore the profile");

    rebuild_environment(&root, "p").fixture("rebuild");

    let trash = state_directory(&root).join("trash");
    let kept = collect_files_recursive(&trash)
        .unwrap_or_default()
        .iter()
        .any(|file| file.file_name().is_some_and(|name| name.to_string_lossy().ends_with("environment.json")));
    assert!(kept, "the previous environment is still restorable from trash");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_interrupted_build_is_not_an_environment()
{
    // A build writes its manifest, then renames staging into place. When
    // the rename failed (a scanner holding a new exe), the manifest stayed:
    // status read it as a built environment, so Play never rebuilt it, and
    // the next rebuild trashed it as the newest environment, so pruning
    // deleted the real previous one with the files the game wrote there.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    fs::write(environment_root(&root, "p").join("written-by-game.txt"), b"keep")
        .fixture("game writes into the environment");
    let manifest_path_value_2 = manifest_path(&root, "p");
    let manifest = fs::read(manifest_path_value_2).fixture("read manifest");
    // A rebuild moves the current environment to the trash before it
    // builds; one interrupted after that leaves only the trashed copy.
    let deployments = deployment_directory(&root, "p");
    super::super::super::trash::move_paths_to_trash(&root, "cow", std::slice::from_ref(&deployments))
        .fixture("the rebuild trashes the current environment");
    // What a build interrupted between its manifest and its rename leaves.
    fs::create_dir_all(&deployments).fixture("leftover folder");
    let manifest_path_value = manifest_path(&root, "p");
    fs::write(manifest_path_value, manifest).fixture("leftover manifest");

    assert!(
        !environment_status(&root, "p").fixture("status").built,
        "a manifest without its root is not a built environment"
    );
    rebuild_environment(&root, "p").fixture("rebuild");

    let trash = state_directory(&root).join("trash");
    let kept = collect_files_recursive(&trash)
        .unwrap_or_default()
        .iter()
        .any(|file| file.file_name().is_some_and(|name| name == "written-by-game.txt"));
    assert!(kept, "the previous environment is still restorable from trash");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_rebuild_keeps_the_script_saves_written_during_play()
{
    // CLEO keeps a script's state for each game save slot in
    // CLEO/cleo_saves, inside the game folder, so a session in an
    // environment wrote it into the environment. A rebuild (any profile
    // change) moved the old environment to the trash, script saves
    // included, and the trash keeps only the last few environments: a
    // script mod's progress was lost. A game save itself lives outside the
    // game folder and is not affected.
    let root = fixture();
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    build_environment(&root, "p").fixture("build");
    let saves = environment_root(&root, "p").join("CLEO").join("cleo_saves");
    fs::create_dir_all(&saves).fixture("the game creates the folder");
    fs::write(saves.join("cs0_0.sav"), b"script state").fixture("a script saves");

    rebuild_environment(&root, "p").fixture("rebuild");

    let kept = environment_root(&root, "p").join("CLEO").join("cleo_saves").join("cs0_0.sav");
    assert_eq!(fs::read(&kept).ok().as_deref(), Some(&b"script state"[..]), "the script save is carried over");
    let stash = state_directory(&root).join("tmp");
    let leftovers = collect_files_recursive(&stash).unwrap_or_default();
    assert!(leftovers.is_empty(), "no carried copy is left behind: {leftovers:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn a_folder_the_game_reaches_through_a_junction_is_in_its_environment()
{
    // Players move a large folder (`audio`, `models`) to another drive and
    // leave a junction in its place. The base walk saw the junction as
    // neither a folder nor a file and skipped it: the environment had none
    // of that folder's files and still verified, so the game started from
    // it without its audio.
    let root = fixture();
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let moved = root.with_extension("moved-audio");
    fs::create_dir_all(moved.join("SFX")).fixture("create the moved folder");
    fs::write(moved.join("SFX").join("GENRL"), b"sound bank").fixture("write a sound bank");
    let junction = |link: &Path, target: &Path| {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run mklink");
        assert!(status.success(), "junction {} -> {}", link.display(), target.display());
    };
    junction(&root.join("audio"), &moved);
    // A junction back to the game folder itself must not walk forever.
    junction(&root.join("loop"), &root);

    build_environment(&root, "p").fixture("build");

    let environment = environment_root(&root, "p");
    let copied = environment.join("audio").join("SFX").join("GENRL");
    assert_eq!(fs::read(&copied).ok().as_deref(), Some(&b"sound bank"[..]), "the sound bank is copied");
    let audio = fs::symlink_metadata(environment.join("audio")).fixture("read the copied folder");
    assert!(!audio.file_type().is_symlink(), "a real folder, not a link back to the shared one");
    assert!(!environment.join("loop").exists(), "the junction back to the game folder is not entered");
    // `remove_dir` takes a junction away without touching its target.
    fs::remove_dir(root.join("audio")).fixture("remove the junction");
    fs::remove_dir(root.join("loop")).fixture("remove the loop");
    fs::remove_dir_all(&root).fixture("remove fixture");
    fs::remove_dir_all(&moved).fixture("remove the moved folder");
}

#[test]
fn a_rebuild_stopped_part_way_leaves_the_current_environment_in_place()
{
    // A rebuild moved the current environment to the trash, then copied the
    // whole game again. Stopped part way (Steam's Stop during minutes of
    // copying on a volume without block cloning), it left no environment:
    // the next launch had to copy everything again from nothing.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let built_at = read_manifest(&root, "p").fixture("read manifest").fixture("manifest").created_unix;

    let stopped = std::panic::catch_unwind(|| {
        let stop = |_: CowBuildProgress| {
            // rust-panic: allow: a test-only stand-in for the process being stopped mid-copy
            // error-type: allow: the fixture injects the interruption the caller is testing
            panic!("stopped part way");
        };
        return rebuild_environment_with_options_and_progress(&root, "p", CowBuildOptions::default(), Some(&stop));
    });

    assert!(stopped.is_err(), "the rebuild was stopped");
    let status = environment_status(&root, "p").fixture("status");
    assert!(status.built, "the current environment is still in place");
    let manifest = read_manifest(&root, "p").fixture("read manifest").fixture("manifest");
    assert_eq!(manifest.created_unix, built_at, "the same one");
    assert!(verify_environment(&root, "p").fixture("verify").ok, "and whole");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
