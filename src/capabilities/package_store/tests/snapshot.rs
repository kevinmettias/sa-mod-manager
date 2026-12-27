//! Tests that the shared package snapshot follows edits to the package files
//! without walking them on every lookup.

use super::*;
use crate::capabilities::package_store::snapshot::SnapshotCache;
use std::time::Duration;

/// Look at the package files on every lookup.
const ALWAYS: Duration = Duration::ZERO;
/// Longer than any test runs.
const NEVER: Duration = Duration::from_secs(60 * 60);

fn write_runtime_package(root: &Path, executable: &str, loader: &str)
{
    let directory = root.join("sample-runtime");
    fs::create_dir_all(&directory).expect("create package directory");
    fs::write(
        directory.join(PACKAGE_MANIFEST_NAME),
        format!(
            "id = \"sample-runtime\"\nversion = \"{TEST_VERSION}\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"sample-runtime\"\ncapabilities = [\"discovery\"]\n"
        ),
    )
    .expect("write package manifest");
    fs::write(
        directory.join("discovery.toml"),
        format!("[discovery]\nexecutables = [\"{executable}\"]\nloaders = [\"{loader}\"]\n"),
    )
    .expect("write discovery spec");
}

fn loaders(set: &PackageSet) -> Vec<String>
{
    return set.runtime_names().loaders.clone();
}

#[test]
fn an_edit_inside_a_package_replaces_the_snapshot_and_every_value_built_from_it()
{
    let root = temp_root("snapshot-edit");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "First.exe", "First.dll");
    let cache = SnapshotCache::new(ALWAYS);
    let current = || {
        return cache
            .current(true, || return Some(roots.clone()))
            .expect("the package roots can be listed");
    };

    let before = current();
    assert_eq!(before.runtime_names().executables, ["first.exe"]);
    assert_eq!(loaders(&before), ["first.dll"]);
    assert!(
        std::ptr::eq(before.records(), current().records()),
        "unchanged package files are not loaded again"
    );

    write_runtime_package(&roots.bundled, "Second.exe", "Second.dll");
    let after = current();
    assert_eq!(after.runtime_names().executables, ["second.exe"]);
    assert_eq!(loaders(&after), ["second.dll"]);
    assert_eq!(
        loaders(&before),
        ["first.dll"],
        "a set a caller already holds keeps answering from the packages it was loaded from"
    );

    fs::remove_dir_all(roots.bundled.join("sample-runtime")).expect("remove the package");
    assert!(loaders(&current()).is_empty(), "a removed package stops contributing");
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn a_reload_answers_other_lookups_from_the_set_it_replaces()
{
    let root = temp_root("snapshot-reload");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "First.exe", "First.dll");
    let cache = SnapshotCache::new(ALWAYS);
    let take_roots = || return Some(roots.clone());
    let lookup = || return cache.current(true, take_roots).map(|set| return loaders(&set));

    let during_the_first_load = cache.current_with(true, take_roots, |roots| {
        assert_eq!(lookup(), None, "a lookup made by the load itself cannot wait for it");
        return load_packages(roots).ok();
    });
    assert!(during_the_first_load.is_some());

    // The stored set counts as just checked for the whole reload.
    let cache = SnapshotCache::new(NEVER);
    cache.current(true, take_roots).expect("the package roots can be listed");
    let lookup = || return cache.current(true, take_roots).map(|set| return loaders(&set));
    write_runtime_package(&roots.bundled, "Second.exe", "Second.dll");
    cache.expire();
    let reloaded = cache
        .current_with(true, take_roots, |roots| {
            // Both lookups would wait forever if the load held the lock.
            assert_eq!(lookup(), Some(vec!["first.dll".to_string()]));
            let elsewhere = std::thread::scope(|scope| return scope.spawn(lookup).join());
            assert_eq!(elsewhere.expect("the other thread answers"), Some(vec!["first.dll".to_string()]));
            return load_packages(roots).ok();
        })
        .expect("the package roots can be listed");
    assert_eq!(loaders(&reloaded), ["second.dll"]);
    assert_eq!(lookup(), Some(vec!["second.dll".to_string()]));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn threads_that_load_the_same_files_together_share_one_set()
{
    let root = temp_root("snapshot-together");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "First.exe", "First.dll");
    let cache = SnapshotCache::new(NEVER);
    let slower = cache
        .current_with(
            true,
            || return Some(roots.clone()),
            |roots| {
                std::thread::scope(|scope| {
                    scope.spawn(|| return cache.current(true, || return Some(roots.clone())));
                });
                return load_packages(roots).ok();
            },
        )
        .expect("the package roots can be listed");
    let stored = cache.current(true, || return None).expect("a set is stored");
    assert!(std::ptr::eq(slower.records(), stored.records()));
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn a_run_keeps_the_packages_it_holds()
{
    let root = temp_root("snapshot-hold");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "Held.exe", "Held.dll");
    let held = load_packages(&roots).expect("load packages");
    let is_held_name = || return crate::constants::is_loader_proxy_file_name("held.dll");

    assert!(!is_held_name(), "the package is not under the platform package roots");
    {
        let _run = held.hold_for_run();
        assert!(is_held_name(), "a lookup deep inside the run reads the held set");
        assert!(
            std::thread::scope(|scope| return scope.spawn(|| return !is_held_name()).join())
                .expect("the other thread answers"),
            "another thread is not part of the run"
        );
        {
            let _inner = PackageSet::default().hold_for_run();
            assert!(!is_held_name());
        }
        assert!(is_held_name(), "an inner run gives the held set back");
    }
    assert!(!is_held_name());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn the_vocabulary_follows_a_package_edit_and_keeps_one_copy_of_equal_rules()
{
    let root = temp_root("snapshot-vocabulary");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "First.exe", "First.dll");
    let directory = roots.bundled.join("sample-runtime");
    let declare = |extension: &str| {
        let manifest = directory.join(PACKAGE_MANIFEST_NAME);
        let text = fs::read_to_string(&manifest)
            .expect("read package manifest")
            .replace("[\"discovery\"]", "[\"discovery\", \"compatibility\"]");
        fs::write(&manifest, text).expect("write package manifest");
        fs::write(
            directory.join("compatibility.toml"),
            format!("[content]\narchive_extensions = [\"{extension}\"]\n"),
        )
        .expect("write compatibility spec");
        let set = load_packages(&roots).expect("load packages");
        return set.vocabulary();
    };
    let first = declare("abc");
    assert_eq!(first.archive_extensions, ["abc"]);
    let second = declare("xyz");
    assert_eq!(second.archive_extensions, ["xyz"]);
    assert_eq!(first.archive_extensions, ["abc"], "a reference taken before the edit stays valid");
    assert!(std::ptr::eq(first, declare("abc")), "equal rules are kept once");
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn package_files_are_not_looked_at_again_before_the_recheck_interval()
{
    let root = temp_root("snapshot-interval");
    let roots = roots_under(&root);
    write_runtime_package(&roots.bundled, "First.exe", "First.dll");
    let cache = SnapshotCache::new(NEVER);
    let mut lookups = 0usize;
    for _ in 0..3
    {
        let set = cache
            .current(true, || {
                lookups += 1;
                return Some(roots.clone());
            })
            .expect("the package roots can be listed");
        assert_eq!(loaders(&set), ["first.dll"]);
    }
    assert_eq!(lookups, 1, "one walk of the package files answers every lookup in the interval");

    // Settings supply the configured roots, so a snapshot taken while they
    // were still loading must not answer once they exist.
    let configured = root.join("configured");
    write_runtime_package(&configured, "Configured.exe", "Configured.dll");
    let before_settings = SnapshotCache::new(NEVER);
    let early = before_settings
        .current(false, || return Some(roots.clone()))
        .expect("the package roots can be listed");
    assert_eq!(loaders(&early), ["first.dll"]);
    let ready = before_settings
        .current(true, || {
            return Some(PackageRoots {
                configured: vec![configured.clone()],
                ..roots.clone()
            });
        })
        .expect("the package roots can be listed");
    assert_eq!(loaders(&ready), ["configured.dll"]);
    fs::remove_dir_all(&root).expect("remove test root");
}
