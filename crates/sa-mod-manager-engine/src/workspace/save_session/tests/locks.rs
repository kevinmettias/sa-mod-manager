//! Session and save-root locks: staleness, nested roots, release on end and overlap across game roots.

use crate::prelude::FixtureValue;
use super::super::locks::root_lock_path;
use super::*;

#[test]
fn a_fresh_empty_lock_is_not_treated_as_stale()
{
    let SessionFixture { root, live: _live } = fixture();
    let state = state_directory(&root);
    fs::create_dir_all(&state).fixture("state dir");
    let path = state.join("save.lock");
    fs::write(&path, "").fixture("empty lock");
    let error = match SaveSessionLock::acquire(&root, "new")
    {
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        Ok(_) => panic!("a fresh empty record has no owner and must fail closed"),
        Err(error) => error,
    };
    assert!(format!("{error}").contains("active"), "{error}");

    fs::File::options()
        .write(true)
        .open(&path)
        .fixture("open lock")
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_MTIME_AGE_SECS))
        .fixture("age lock");
    let lock = SaveSessionLock::acquire(&root, "new")
        .fixture("an old empty lock is stale");
    drop(lock);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn nested_save_roots_are_refused_within_one_session()
{
    let base = std::env::temp_dir().join(format!(
        "sa-mod-manager-overlap-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let parent = base.join("saves");
    let child = parent.join("episodes");
    fs::create_dir_all(&child).fixture("roots");
    let lock_dir = base.join("locks");
    let roots = [
        SaveRootSource {
            label: "saves",
            path: &parent,
        },
        SaveRootSource {
            label: "episodes",
            path: &child,
        },
    ];
    let error = SaveRootLocks::acquire(&lock_dir, &base.join("game"), "s1", &roots)
        .expect_err("nested roots must be refused");
    assert!(format!("{error}").contains("overlap"));
    fs::remove_dir_all(&base).fixture("remove fixture");
}

#[test]
fn ending_a_session_releases_its_root_locks()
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
    let lock_path = root_lock_path(&root_lock_directory(&root), &live);
    assert!(lock_path.is_file(), "begin holds the root lock");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
    assert!(!lock_path.is_file(), "end releases the root lock");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn root_locks_block_overlapping_roots_across_game_roots()
{
    let base = std::env::temp_dir().join(format!(
        "sa-mod-manager-root-locks-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let live = base.join("live");
    fs::create_dir_all(&live).fixture("live");
    fs::write(live.join("GTASAsf1.b"), b"pre").fixture("save");
    let root_a = base.join("a");
    let root_b = base.join("b");
    fs::create_dir_all(&root_a).fixture("a");
    fs::create_dir_all(&root_b).fixture("b");
    let lock_dir = base.join("locks");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    // A live session in game root A owns the root.
    let prepared = session_record(&root_a, "s1", &live, "prepared");
    write_session(&root_a, &prepared).fixture("journal");
    let locks_a = SaveRootLocks::acquire(&lock_dir, &root_a, "s1", &roots)
        .fixture("lock a");
    locks_a.keep();
    let error = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
        .expect_err("overlap must be refused");
    let message = format!("{error}");
    assert!(
        message.contains("in use") || message.contains("overlaps"),
        "{message}"
    );
    assert!(message.contains("s1"));

    // Finalizing A's session makes the lock stale; B may then proceed.
    let finalized = session_record(&root_a, "s1", &live, "finalized");
    write_session(&root_a, &finalized).fixture("finalize");
    let locks_b = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
        .fixture("stale lock cleared");
    locks_b.keep();
    fs::remove_dir_all(&base).fixture("remove fixture");
}
