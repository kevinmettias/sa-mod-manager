//! Tests of the debris sweeps: atomic-write staging files, stale staging folders, killed commands' scratch and trashed debris.

use super::*;

#[test]
fn collects_only_old_atomic_staging_files()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-debris-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    let stale = profiles.join("p.json.staging-1-0");
    let fresh = profiles.join("q.json.staging-2-0");
    fs::write(&stale, b"partial").fixture("write stale");
    fs::write(&fresh, b"live").fixture("write fresh");
    fs::File::options()
        .write(true)
        .open(&stale)
        .fixture("open stale")
        .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
        .fixture("age stale");
    let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");
    assert!(
        report.staging.iter().any(|path| path == &stale),
        "old debris is collected"
    );
    assert!(
        !report.staging.iter().any(|path| path == &fresh),
        "a fresh staging file may belong to a live writer"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn debris_inside_a_stale_staging_folder_is_collected_with_the_folder()
{
    // The debris walk also descended into staging/, so a stale folder and
    // a stale `*.staging-*` file inside it were both listed. Trashing the
    // folder moved the file with it, the file's own move then failed, and
    // gc stopped half-way with a batch recording a file it never moved.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-staging-nested-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let folder = state_directory(&root).join("staging").join("old-import");
    fs::create_dir_all(&folder).fixture("create fixture");
    let debris = folder.join("x.json.staging-1-0");
    fs::write(&debris, b"partial").fixture("write fixture");
    backdate_file_time(&debris);
    backdate_file_time(&folder);

    let report = run_gc_with(&root, &GcOptions::default()).fixture("gc completes");

    assert_eq!(report.staging, vec![folder.clone()]);
    assert!(!folder.exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn scratch_a_killed_command_left_is_collected_but_a_running_ones_is_kept()
{
    // Commands keep scratch under the manager's tmp/ while they work (an
    // unpacked package under analysis, a VFS launch's staging) and remove
    // it when they finish. One killed meanwhile left it there for good:
    // gc swept staging/ but never tmp/, and an unpacked package can be
    // gigabytes.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-scratch-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let tmp = state_directory(&root).join("tmp");
    let abandoned = tmp.join("unpacked-4294967294-0");
    let running = tmp.join(format!("vfs-launch-{}-1", std::process::id()));
    for folder in scratch_folders(&abandoned, &running)
    {
        fs::create_dir_all(folder).fixture("create scratch");
        let file = folder.join("payload.bin");
        fs::write(&file, b"unpacked").fixture("write scratch");
        backdate_file_time(&file);
        backdate_file_time(folder);
    }

    let report = run_gc_with(&root, &GcOptions::default()).fixture("gc completes");

    assert!(report.staging.contains(&abandoned), "{:?}", report.staging);
    assert!(!abandoned.exists(), "the abandoned scratch is collected");
    assert!(running.exists(), "scratch a running process owns is kept");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// How many scratch folders the fixture creates.
pub(super) const SCRATCH_FOLDER_COUNT: usize = 2;

/// The scratch folders the fixture creates: one abandoned, one running.
pub(super) fn scratch_folders<'a>(
abandoned: &'a Path,
running: &'a Path,
) -> [&'a Path; SCRATCH_FOLDER_COUNT]
{
return [abandoned, running];
}

#[test]
fn trashed_debris_is_not_collected_again()
{
    // Debris already in trash/ still matched `*.staging-*` and was old, so
    // every gc moved it into a fresh batch: it never expired, and the
    // batch it left could no longer restore it.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-staging-trash-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    let debris = profiles.join("p.json.staging-1-0");
    fs::write(&debris, b"partial").fixture("write fixture");
    backdate_file_time(&debris);
    let first = run_gc_with(&root, &GcOptions::default()).fixture("first gc");
    assert_eq!(first.staging, vec![debris]);

    let second = run_gc_with(&root, &GcOptions::default()).fixture("second gc");

    assert!(second.staging.is_empty(), "{:?}", second.staging);
    assert!(second.trash_batches.is_empty(), "{:?}", second.trash_batches);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
