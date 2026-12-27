//! A session's normal cycle: begin materializes the set, end captures the progress and restores the live saves, and what that capture holds.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{
    NewSaveSetSource, create_save_set,
};
use super::*;

#[test]
fn begin_materializes_then_end_captures_and_restores()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    // Change the set's active revision by capturing a second state.
    fs::write(live.join("GTASAsf1.b"), b"vault").fixture("write vault");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "vault state",
        source: "live",
        make_active: true,
        options: CaptureOptions::default(),
    }).fixture("capture");
    fs::write(live.join("GTASAsf1.b"), b"pre").fixture("restore pre");

    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    assert_eq!(session.state, "materialized");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"vault");
    fs::write(live.join("GTASAsf1.b"), b"progress").fixture("game progress");
    record_session_game_exit(&root, &session.session_id, Some(0));

    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    assert!(ended.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    let diff = ended.save_diff.fixture("session diff");
    assert_eq!(diff.changed, 1, "the written save changed");
    assert_eq!(diff.added, 0);
    assert_eq!(diff.removed, 0);
    let stored = read_session(&root, &session.session_id).fixture("read finalized");
    assert!(
        stored.result_diff.is_some(),
        "the progress summary is part of the session history"
    );
    assert_eq!(
        stored.game.exit_code,
        Some(0),
        "the game exit code is gameplay evidence"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_coordinates_multiple_save_roots()
{
    let SessionFixture { root, live } = fixture();
    let episodes = root.join("episodes");
    fs::create_dir_all(&episodes).fixture("episodes");
    fs::write(episodes.join("SLOT1.b"), b"episode-pre").fixture("episode save");
    let roots = [
        SaveRootSource {
            label: "saves",
            path: &live,
        },
        SaveRootSource {
            label: "episodes",
            path: &episodes,
        },
    ];
    create_save_set(&root, "both", None, NewSaveSetSource::Live(&roots))
        .fixture("create");
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "both",
        revision: None,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // The game progresses in both roots.
    fs::write(live.join("GTASAsf1.b"), b"main-progress").fixture("main");
    fs::write(episodes.join("SLOT1.b"), b"episode-progress").fixture("episode");
    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    assert!(ended.live_restored);
    // Both roots are restored to the pre-session state.
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    assert_eq!(
        fs::read(episodes.join("SLOT1.b")).fixture("read"),
        b"episode-pre"
    );
    // Both roots' progress is in the captured revision.
    let index = read_save_set_index(&root, "both").fixture("index");
    let active = index.active.fixture("active");
    let revision = index
        .revisions
        .iter()
        .find(|revision| revision.id == active)
        .fixture("revision");
    assert_eq!(revision.roots.len(), SAMPLE_ROOT_COUNT);
    let contents = revision
        .roots
        .iter()
        .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
        .collect::<Vec<_>>();
    assert!(contents.contains(&"GTASAsf1.b"));
    assert!(contents.contains(&"SLOT1.b"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(test)]
#[test]
fn session_diff_reports_semantic_progress()
{
    let SessionFixture { root, live } = fixture();
    // Save details come from the plugin of the game installed at the root.
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the game");
        let sample_save_bytes_value_6 =
        super::super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_POINTS);
    fs::write(
        live.join("GTASAsf1.b"),sample_save_bytes_value_6,
    )
    .fixture("first save");
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
        let sample_save_bytes_value_5 =
        super::super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_POINTS);
    fs::write(
        live.join("GTASAsf1.b"),sample_save_bytes_value_5,
    )
    .fixture("progress save");
    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    let diff = ended.save_diff.fixture("session diff");
    assert_eq!(
        diff.from_save.as_ref().and_then(|save| return save.facts.get("money")),
        Some(&i64::from(OLD_MONEY).into())
    );
    assert_eq!(
        diff.to_save.as_ref().and_then(|save| return save.facts.get("money")),
        Some(&i64::from(NEW_MONEY).into())
    );
    assert_eq!(
        diff.to_save.as_ref().and_then(|save| return save.facts.get("completed")),
        Some(&super::super::super::save_inspect::sample_save_completed(NEW_POINTS).into())
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_captures_from_the_revision_it_launched()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
    // Another capture moves the set's active revision while the game runs.
    let elsewhere =
        capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "elsewhere",
        source: "live",
        make_active: true,
        options: CaptureOptions::default(),
    }).fixture("rev2");
    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    let index = read_save_set_index(&root, "main").fixture("index");
    let captured = index
        .revisions
        .iter()
        .find(|revision| revision.id == ended.captured_revision)
        .fixture("captured revision");
    assert_eq!(
        captured.parent.as_deref(),
        Some(session.revision.as_str()),
        "the parent is the launched revision, not whatever became active meanwhile"
    );
    assert_ne!(captured.parent.as_deref(), Some(elsewhere.id.as_str()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn in_game_deletions_are_mirrored_in_the_active_set_and_kept_in_history()
{
    let SessionFixture { root, live } = fixture();
    fs::write(live.join("GTASAsf2.b"), b"keep").fixture("write");
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // The game deletes one save and writes a new one during the session.
    fs::remove_file(live.join("GTASAsf1.b")).fixture("delete");
    fs::write(live.join("GTASAsf3.b"), b"new").fixture("new");
    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    assert!(ended.live_restored);

    let index = read_save_set_index(&root, "main").fixture("index");
    let active = index.active.clone().fixture("active");
    let revision = index
        .revisions
        .iter()
        .find(|revision| revision.id == active)
        .fixture("active revision");
    let paths = revision
        .roots
        .iter()
        .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
        .collect::<Vec<_>>();
    assert!(paths.contains(&"GTASAsf2.b"));
    assert!(paths.contains(&"GTASAsf3.b"));
    assert!(!paths.contains(&"GTASAsf1.b"), "the active set mirrors the deletion");
    assert!(
        index.revisions.iter().any(|revision| {
            revision.id != active
                && revision
                    .roots
                    .iter()
                    .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
        }),
        "history keeps the deleted save"
    );
    // The pre-session live set is restored, so the in-game deletion does
    // not leak back into the live directory.
    assert!(live.join("GTASAsf1.b").is_file());
    assert!(!live.join("GTASAsf3.b").exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_players_music_and_photos_stay_out_of_a_save_set()
{
    // GTA San Andreas keeps the radio's `User Tracks` and the camera's
    // `Gallery` in the user-files folder beside the saves. A session
    // treated them as save state: a new song or photo refused the session
    // as changed outside the manager, materializing a set moved them out
    // for the whole play session, and accepting them copied the music
    // library into the vault.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let media = [
        live.join("User Tracks").join("song.mp3"),
        live.join("Gallery").join("gallery1.jpg"),
    ];
    for file in &media
    {
        fs::create_dir_all(file.parent().fixture("media folder")).fixture("create media folder");
        fs::write(file, b"media").fixture("write media");
    }
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];

    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin while the player's media changed");
    for file in &media
    {
        assert!(file.is_file(), "{} stays during play", file.display());
    }
    fs::write(live.join("GTASAsf2.b"), b"progress").fixture("the game saves");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

    for file in &media
    {
        assert!(file.is_file(), "{} stays after the session", file.display());
    }
    let index = read_save_set_index(&root, "main").fixture("index");
    let captured_media: Vec<&str> = index
        .revisions
        .iter()
        .flat_map(|revision| revision.roots.iter())
        .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
        .filter(|path| path.starts_with("User Tracks/") || path.starts_with("Gallery/"))
        .collect();
    assert!(captured_media.is_empty(), "the vault holds no media: {captured_media:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_leaves_the_cloud_clients_record_and_unchanged_saves_alone()
{
    // The Rockstar launcher keeps `cloudsavedata.dat`, its record of the last
    // cloud sync, in each profile folder and rewrites it while it runs. A
    // session swapped an old copy in and out under the running launcher, and
    // rewrote every save even when its bytes were the same, so each had a new
    // time: the launcher reported every save as a conflict with the cloud.
    let SessionFixture { root, live } = fixture();
    let record = live.join("Profiles").join("C3BFDF1A").join("cloudsavedata.dat");
    fs::create_dir_all(record.parent().fixture("profile folder")).fixture("create profile folder");
    fs::write(&record, b"launcher record 1").fixture("the launcher's record");
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    fs::File::options()
        .write(true)
        .open(live.join("GTASAsf1.b"))
        .fixture("open the save")
        .set_modified(old)
        .fixture("age the save");
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];

    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    assert_eq!(fs::read(&record).fixture("read the record"), b"launcher record 1", "left in place");
    fs::write(&record, b"launcher record 2").fixture("the launcher syncs while the game runs");
    fs::write(live.join("GTASAsf2.b"), b"progress").fixture("the game saves");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

    assert_eq!(fs::read(&record).fixture("read the record"), b"launcher record 2", "the launcher's own record stays");
    let modified = fs::metadata(live.join("GTASAsf1.b")).fixture("save metadata").modified().fixture("modified");
    assert_eq!(modified, old, "an unchanged save is not rewritten");
    let index = read_save_set_index(&root, "main").fixture("index");
    let captured: Vec<&str> = index
        .revisions
        .iter()
        .flat_map(|revision| revision.roots.iter())
        .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
        .filter(|path| path.ends_with("cloudsavedata.dat"))
        .collect();
    assert!(captured.is_empty(), "the vault holds no cloud record: {captured:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn begin_set(root: &Path, live: &Path, set: &str) -> SaveSession
{
    let roots = [SaveRootSource {
        label: "saves",
        path: live,
    }];
    return begin_save_session(BeginSaveSession {
        game_root: root,
        save_set: set,
        revision: None,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
}

#[test]
fn a_set_that_holds_the_save_folder_leaves_its_progress_there()
{
    // Every session put the pre-session saves back. With one save line that
    // undid each session's progress in the folder the Rockstar launcher
    // syncs: the folder and the cloud flipped between two autosaves, and the
    // launcher reported a conflict on every launch.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let first = begin_set(&root, &live, "main");
    fs::write(live.join("GTASAsf1.b"), b"autosave 1").fixture("the game autosaves");
    let ended = end_save_session(&root, Some(&first.session_id), LiveSaves::Auto).fixture("end");
    assert!(!ended.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"autosave 1", "the progress stays");

    let second = begin_set(&root, &live, "main");
    assert!(second.external_changes.is_empty(), "nothing changed outside the manager");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"autosave 1", "nothing moves");
    fs::write(live.join("GTASAsf1.b"), b"autosave 2").fixture("the game autosaves again");
    end_save_session(&root, Some(&second.session_id), LiveSaves::Auto).fixture("end");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"autosave 2");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn two_sets_take_turns_with_the_save_folder()
{
    // The folder holds the line of whichever set played last. Another set's
    // launch swaps its own in without calling the first set's saves a change
    // made outside the manager, and each set gets its own line back.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "other", None, NewSaveSetSource::Live(&roots)).fixture("create other");
    let main = begin_set(&root, &live, "main");
    fs::write(live.join("GTASAsf1.b"), b"main progress").fixture("main plays");
    end_save_session(&root, Some(&main.session_id), LiveSaves::Auto).fixture("end main");

    let other = begin_set(&root, &live, "other");
    assert!(other.external_changes.is_empty(), "main's saves are a switch, not an outside change");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre", "other's line is swapped in");
    fs::write(live.join("GTASAsf1.b"), b"other progress").fixture("other plays");
    end_save_session(&root, Some(&other.session_id), LiveSaves::Auto).fixture("end other");

    let again = begin_set(&root, &live, "main");
    assert!(again.external_changes.is_empty());
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"main progress", "main's line comes back");
    end_save_session(&root, Some(&again.session_id), LiveSaves::Auto).fixture("end main again");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_edit_of_another_sets_save_stays_with_that_set()
{
    // The folder held `cheats`' save and its owner edited it. The next launch
    // was of `main`, and it took the edited save as main's own progress.
    let SessionFixture { root, live } = fixture();
    let save = live.join("SGTA404");
    fs::write(&save, b"start").fixture("a GTA IV save");
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "cheats", None, NewSaveSetSource::Live(&roots)).fixture("create cheats");
    for (set, progress) in [("main", b"main progress".as_slice()), ("cheats", b"cheats progress".as_slice())]
    {
        let session = begin_set(&root, &live, set);
        fs::write(&save, progress).fixture("the game saves");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
    }
    let main_before = read_save_set_index(&root, "main").fixture("main").active;
    fs::write(&save, b"cheats edited").fixture("edit the save in the folder");

    let session = begin_set(&root, &live, "main");

    assert_eq!(fs::read(&save).fixture("read"), b"main progress", "main continues its own line");
    assert_eq!(Some(session.revision.clone()), main_before, "and gains no revision from the edit");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end main");
    let session = begin_set(&root, &live, "cheats");
    assert_eq!(fs::read(&save).fixture("read"), b"cheats edited", "cheats has its edit");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end cheats");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saves_no_set_holds_come_back_after_every_session()
{
    // A set created empty gave the player's own saves back after its first
    // session, then took the folder for its own and kept them out for good.
    let SessionFixture { root, live } = fixture();
    let save = live.join("GTASAsf1.b");
    fs::write(&save, b"the player's own").fixture("own save");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&roots)).fixture("create fresh");
    for run in ["first", "second", "third"]
    {
        let session = begin_set(&root, &live, "fresh");
        fs::write(&save, format!("{run} run")).fixture("the game saves");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
        assert!(ended.live_restored, "{run}");
        assert_eq!(fs::read(&save).fixture("read"), b"the player's own", "{run}");
    }
    // Played on without the manager, they are still nobody's line.
    fs::write(&save, b"the player's own, later").fixture("own progress");
    let session = begin_set(&root, &live, "fresh");
    assert_eq!(fs::read(&save).fixture("read"), b"third run");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
    assert_eq!(fs::read(&save).fixture("read"), b"the player's own, later");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launcher_rewriting_a_profile_file_does_not_make_the_old_saves_the_line()
{
    // GTA IV: the active revision held the newer autosave and the folder the
    // old one, put back by an older session's end. The Rockstar launcher then
    // rewrote a profile file. That one outside change would have made the
    // launch adopt the whole folder, old autosave included, as the line.
    let SessionFixture { root, live } = fixture();
    let profile = live.join("Profiles").join("C3BFDF1A");
    fs::create_dir_all(&profile).fixture("profile folder");
    fs::write(profile.join("SGTA412"), b"old autosave").fixture("old autosave");
    fs::write(profile.join("501C4FD0.dat"), b"profile 1").fixture("launcher profile file");
    make_set(&root, &live);
    let first = begin_set(&root, &live, "main");
    fs::write(profile.join("SGTA412"), b"new autosave").fixture("the game autosaves");
    end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("an older end put the saves back");
    let newest = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    fs::write(profile.join("501C4FD0.dat"), b"profile 2").fixture("the launcher rewrites its file");

    let second = begin_set(&root, &live, "main");

    assert_eq!(second.revision, newest, "the session begins from the newer autosave");
    assert_eq!(fs::read(profile.join("SGTA412")).fixture("read"), b"new autosave");
    end_save_session(&root, Some(&second.session_id), LiveSaves::Auto).fixture("end");
    assert_eq!(fs::read(profile.join("SGTA412")).fixture("read"), b"new autosave", "and it stays");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn ending_a_kept_session_restores_the_newest_save_after_a_cloud_sync_tie()
{
    // GTA IV auto-loads the save file with the newest modification time. The
    // Rockstar Launcher syncs changed saves after the game closes and swaps
    // them into place at the same second, so both the older manual slot and
    // the newer autosave ended up equally new and the game loaded the older
    // manual save. The session captures the tied folder (ordering the files by
    // in-game state) and writes the ordered times back to the live folder.
    use super::super::super::save_sets::{file_mtime_nanos, sample_gta_iv_save_bytes, set_file_mtime_nanos};
    let SessionFixture { root, live } = fixture();
    // The game's own package says which save was played last.
    fs::write(root.join("GTAIV.exe"), b"exe").fixture("write the executable");
    let profile = live.join("Profiles").join("C3BFDF1A");
    fs::create_dir_all(&profile).fixture("profile folder");
    let manual = profile.join("SGTA404");
    let autosave = profile.join("SGTA412");
    let base = 1_700_000_000_000_000_000u64;
    fs::write(&manual, sample_gta_iv_save_bytes(14_000_000, 1, 7, 18, 0)).fixture("manual save");
    fs::write(&autosave, sample_gta_iv_save_bytes(14_100_000, 1, 7, 20, 0)).fixture("autosave");
    set_file_mtime_nanos(&manual, base).fixture("date manual save");
    set_file_mtime_nanos(&autosave, base + 1_000_000_000).fixture("date autosave");
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // The player progresses and both slots are written.
    fs::write(&manual, sample_gta_iv_save_bytes(15_000_000, 1, 8, 6, 5)).fixture("manual progress");
    fs::write(&autosave, sample_gta_iv_save_bytes(15_500_000, 1, 8, 12, 37)).fixture("autosave progress");
    // The launcher's cloud-save sync swaps both changed saves in place in the
    // same second, tying their modification times.
    let tied = base + 3_600 * 1_000_000_000;
    set_file_mtime_nanos(&manual, tied).fixture("tie manual save");
    set_file_mtime_nanos(&autosave, tied).fixture("tie autosave");

    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");

    assert!(!ended.live_restored, "the session keeps its saves in the folder");
    let newest_time = file_mtime_nanos(&autosave).fixture("autosave time");
    assert!(newest_time > tied, "the newer in-game save is moved past the tied second: {newest_time} vs {tied}");
    assert_eq!(file_mtime_nanos(&manual), Some(tied), "the older manual save keeps its cloud-synced time");
    let index = read_save_set_index(&root, "main").fixture("index");
    let last_live = index.last_live.expect("last live manifest");
    let recorded_autosave = last_live
        .first()
        .expect("the manifest of the save folder")
        .files
        .iter()
        .find(|file| file.path.ends_with("SGTA412"))
        .expect("autosave entry")
        .mtime_unix_nanos
        .expect("recorded autosave time");
    assert_eq!(recorded_autosave, newest_time, "the set records the ordered live times");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
