//! Checks before a session begins: outside changes, cloud paths, an active session, and configuration and game-version warnings.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{
    NewSaveSetSource, create_save_set,
};
use super::*;

#[test]
fn a_set_created_empty_does_not_flag_the_shared_saves_as_outside_changes()
{
    // An empty set recorded the live folder as empty although it held
    // the shared saves, so its first launch reported every shared save as
    // "changed outside the manager": the CLI refused (and could not
    // re-create the now existing set), and accepting stored the shared
    // saves in the new, supposedly empty set.
    let SessionFixture { root, live } = fixture();
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&roots))
        .fixture("create an empty set over a folder holding shared saves");

    let preflight = preflight_save_session(SessionPreflight {
    game_root: &root,
    save_set: "fresh",
    revision: None,
    roots: &roots,
    profile: Some("p"),
})
        .fixture("preflight");
    assert!(
        preflight.external_changes.is_empty(),
        "the shared saves are not this set's outside changes: {:?}",
        preflight.external_changes
    );
    begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "fresh",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("the first launch of an empty set proceeds");
    assert!(!live.join("GTASAsf1.b").exists(), "the empty set is what is live now");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn external_changes_to_a_chosen_revision_are_refused_then_preserved_when_accepted()
{
    // Launching a chosen revision would replace what the folder gained
    // outside a session, so that is refused until accepted.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    // Simulate an outside change: the set's last_live still says "pre".
    fs::write(live.join("GTASAsf2.b"), b"outside").fixture("write outside");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let chosen = read_save_set_index(&root, "main").fixture("index").active.fixture("an active revision");
    let error = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: Some(&chosen),
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .expect_err("external change");
    assert!(format!("{error}").contains("outside the manager"));

    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: Some(&chosen),
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: true,
        allow_cloud: true,
    })
    .fixture("accepted");
    assert!(!session.external_changes.is_empty());
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(index
        .revisions
        .iter()
        .any(|revision| revision.source == "external"));
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn warns_when_the_same_profile_changed_its_mod_configuration()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    let write_profile = |body: &str| {
        fs::write(profiles.join("p.json"), body).fixture("profile");
    };
    write_profile(r#"{"version":1,"name":"p","mods":[]}"#);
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
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

    let unchanged = preflight_save_session(SessionPreflight {
    game_root: &root,
    save_set: "main",
    revision: None,
    roots: &roots,
    profile: Some("p"),
})
        .fixture("preflight");
    assert!(
        unchanged
            .warnings
            .iter()
            .all(|warning| !warning.contains("mod configuration"))
    );

    write_profile(r#"{"version":1,"name":"p","mods":[],"launch_args":["-x"]}"#);
    let changed = preflight_save_session(SessionPreflight {
    game_root: &root,
    save_set: "main",
    revision: None,
    roots: &roots,
    profile: Some("p"),
})
        .fixture("preflight");
    assert!(
        changed
            .warnings
            .iter()
            .any(|warning| warning.contains("mod configuration")),
        "a changed profile configuration is reported"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_second_session_is_refused_while_one_is_active()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let first = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("first");
    let error = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .expect_err("second session");
    assert!(format!("{error}").contains("active"));
    end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end first");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn sessions_record_the_configuration_hash()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    let profile_path = profiles.join("p.json");
    fs::write(
        &profile_path,
        r#"{"version":1,"name":"p","mods":[]}"#,
    )
    .fixture("write profile");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let first = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("first");
    let first_hash = first.revisions.configuration.clone().fixture("hash");
    end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end");

    fs::write(
        &profile_path,
        r#"{"version":1,"name":"p","mods":[],"note":"changed"}"#,
    )
    .fixture("change profile");
    let second = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("second");
    let second_hash = second.revisions.configuration.clone().fixture("hash");
    assert_ne!(first_hash, second_hash);
    end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).fixture("end second");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_cloud_path_requires_explicit_consent()
{
    let SessionFixture { root, live: _live } = fixture();
    let cloud = root.join("OneDrive").join("saves");
    fs::create_dir_all(&cloud).fixture("create cloud");
    fs::write(cloud.join("GTASAsf1.b"), b"cloud").fixture("write");
    let roots = [SaveRootSource {
        label: "saves",
        path: &cloud,
    }];
    create_save_set(&root, "cloud", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let error = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "cloud",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: false,
    })
    .expect_err("cloud");
    assert!(format!("{error}").contains("cloud-synced"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn warns_when_a_set_was_last_used_with_another_game_version()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let version_dir = state_directory(&root).join("game");
    fs::create_dir_all(&version_dir).fixture("version dir");
    let write_version = |variant: &str, executable: &str| {
        fs::write(
            version_dir.join("version.json"),
            format!(
                r#"{{"version":1,"adapter":"gta-sa","variant":"{variant}","display":"{variant}","exe_fingerprint":"{executable}","detected_unix":1,"generation":1,"evidence":[]}}"#
            ),
        )
        .fixture("write version");
    };
    write_version("gta-sa-us-1.0", "aaa");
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
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

    let same =
        preflight_save_session(SessionPreflight {
    game_root: &root,
    save_set: "main",
    revision: None,
    roots: &roots,
    profile: None,
}).fixture("preflight");
    assert!(same.warnings.is_empty());

    write_version("gta-sa-steam-3.0", "bbb");
    let changed =
        preflight_save_session(SessionPreflight {
    game_root: &root,
    save_set: "main",
    revision: None,
    roots: &roots,
    profile: None,
}).fixture("preflight");
    assert!(changed.warnings.iter().any(|warning| warning.contains("game variant")));
    assert!(changed.warnings.iter().any(|warning| warning.contains("executable")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_continues_from_progress_the_folder_gained_outside_a_session()
{
    // The Rockstar launcher started GTA IV after the managed session had
    // ended; the game saved into the folder outside any session. The next
    // launch refused it as "changed outside the manager", or, accepted, put
    // the set's older save over it.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    fs::write(live.join("GTASAsf1.b"), b"played outside").fixture("progress outside a session");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];

    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("the launch continues");

    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"played outside", "not replaced");
    let index = read_save_set_index(&root, "main").fixture("index");
    let active = index.active.clone().fixture("an active revision");
    assert_eq!(session.revision, active, "the session begins from it");
    assert!(index.revisions.iter().any(|revision| revision.id == active && revision.source == "external"));
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"played outside", "and it stays");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
