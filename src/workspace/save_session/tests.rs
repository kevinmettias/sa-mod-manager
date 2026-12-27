use super::*;
use crate::prelude::FixtureValue;

mod capture_and_restore;
mod failed_runs;
mod preflight;
mod recovery;
mod locks;
mod game_process;
mod abandoned;
mod folder_holder;
mod interrupted_play;
mod session_order;
mod edited_set;

/// Fixture values: the save session under judgment is what these name.
const SAMPLE_ROOT_COUNT: usize = 2;
const OLD_MONEY: i32 = 100;
const OLD_MISSIONS: u32 = 5;
const NEW_MONEY: i32 = 200;
const NEW_MISSIONS: u32 = 6;
const SAMPLE_MTIME_AGE_SECS: u64 = 700;
use super::super::save_sets::{
    NewSaveSetSource, create_save_set,
};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Fixture paths handed back by `fixture`.
struct SessionFixture
{
    root: PathBuf,
    live: PathBuf,
}

fn fixture() -> SessionFixture
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-save-session-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let live = root.join("live");
    fs::create_dir_all(&live).fixture("create live");
    fs::write(live.join("GTASAsf1.b"), b"pre").fixture("write save");
    return SessionFixture { root, live };
}

fn make_set(root: &Path, live: &Path)
{
    let roots = [SaveRootSource {
        label: "saves",
        path: live,
    }];
    create_save_set(root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create set");
}

fn session_record(
    game_root: &Path,
    session_id: &str,
    live: &Path,
    state: &str,
) -> SaveSession
{
    return SaveSession {
        live_owned: false,
        given_up: false,
        waiting: false,
        version: 1,
        session_id: session_id.to_string(),
        state: state.to_string(),
        save_set: "main".to_string(),
        revision: "r".to_string(),
        profile: "p".to_string(),
        game: SessionGame {
            root: game_root.display().to_string(),
            ..Default::default()
        },
        revisions: SessionRevisions::default(),
        adapter: None,
        backend: "test".to_string(),
        roots: vec![SaveSessionRoot {
            label: "saves".to_string(),
            path: live.display().to_string(),
            pre_files: Vec::new(),
            pre_bytes: 0,
        }],
        started_unix: unix_now(),
        updated_unix: unix_now(),
        cloud_sync: false,
        external_changes: Vec::new(),
        result_diff: None,
        pending_capture_id: None,
        owner_pid: None,
        owner_pid_start: None,
        notes: Vec::new(),
    };
}
