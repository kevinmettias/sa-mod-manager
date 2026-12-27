//! Shared helpers for unit tests.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

mod loader_game;
mod made_up_loaders;
mod stub_archives;
mod stub_games;
mod stub_saves;

pub(crate) use self::loader_game::LoaderGame;
pub(crate) use self::made_up_loaders::MadeUpGame;
pub(crate) use self::stub_archives::{
    LINKABLE_BYTES,
    ArchiveGame, COPIES_AND_LISTS, LEAVES_SLOT_OUT, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE, StubStrategy, pack,
};
pub(crate) use self::stub_games::{
    AddedPackages, StubGame, added_package_root, packages_with_added,
};
pub(crate) use self::stub_saves::{SAVE_FILE, SaveGame};

/// What the save rules of `spec` say about a file name, with its strategy
/// resolved the way every production caller resolves it.
pub(crate) fn recognised_save(
    spec: &SaveSpec,
    name: &str,
) -> Option<crate::capabilities::SaveName>
{
    return crate::capabilities::SaveMatcher::resolve(spec)
        .and_then(|matcher| return matcher.recognise(Path::new(env!("CARGO_MANIFEST_DIR")), name))
        .fixture("the save strategy answers");
}

pub(crate) const ADAPTER_SA: &str = "gta-sa";
pub(crate) const ADAPTER_IV: &str = "gta-iv";
pub(crate) const ADAPTER_V: &str = "gta-v";
pub(crate) const ADAPTER_ROW_2: &str = "saints-row-2";
pub(crate) const ADAPTER_ROW_3: &str = "saints-row-3";
pub(crate) const ADAPTER_ROW_3_REMASTERED: &str = "saints-row-3-remastered";

/// Build a tiny WebAssembly plugin module that always returns `response` for
/// its exported `run`, and wrap it in the manifest spec the host invokes. The
/// fixture exercises real sandbox execution without a compiler toolchain.
#[cfg(test)]
pub(crate) fn stub_plugin(
    root: &Path,
    plugin_id: &str,
    operations: &[&str],
    response: &str,
) -> crate::capabilities::package_store::ExternalPluginSpec
{
    fs::create_dir_all(root).fixture("create plugin fixture root");
    let escaped = response.replace('\\', "\\\\").replace('"', "\\\"");
    let wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{escaped}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        response.len()
    );
    let module_path = root.join("plugin.wasm");
    fs::write(&module_path, wat::parse_str(&wat).expect("compile stub plugin"))
        .fixture("write stub plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: CodecId::parse(plugin_id).expect("valid stub plugin id"),
        module: "plugin.wasm".to_string(),
        contract: crate::capabilities::package_store::MODULE_CONTRACT.to_string(),
        operations: operations.iter().map(|operation| operation.to_string()).collect(),
        module_path,
    };
}

/// A unique temporary directory for one test fixture.
#[cfg(test)]
pub(crate) fn test_fixture_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).fixture("create test fixture root");
    return root;
}

/// Tests wait up to three seconds, in polls fifty milliseconds apart: on a busy
/// machine a virus scanner holds a new file open for longer than a moment.
const WAIT_ATTEMPTS: usize = 60;
const WAIT_POLL_MS: u64 = 50;

/// Remove a fixture tree, retrying briefly: Windows can transiently report
/// DirectoryNotEmpty while a just-written backup or hardlink is still being
/// finalized by the filesystem or an AV scanner.
pub(crate) fn remove_fixture_tree(root: &Path)
{
    let mut removed = false;
    for _ in 0..WAIT_ATTEMPTS
    {
        if fs::remove_dir_all(root).is_ok()
        {
            removed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(WAIT_POLL_MS));
    }
    assert!(
        removed,
        "test fixture directory could not be removed: {}",
        root.display()
    );
}

/// Remove `path` when this test process exits. A test binary has no teardown
/// hook, so a folder every test of one process shares (its state-backup root)
/// was left behind by each run. The C runtime's exit handlers run once the
/// harness has finished every test, whether they passed or failed.
pub(crate) fn remove_at_exit(path: &Path)
{
    // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
    // scope: allow: the at-exit list is the process's one teardown registry, filled through a once-only registration
    static PATHS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    static REGISTER: std::sync::Once = std::sync::Once::new();

    unsafe extern "C"
    {
        #[link_name = "atexit"]
        fn register_atexit(callback: extern "C" fn()) -> i32;
    }

    extern "C" fn remove_registered()
    {
        let paths = PATHS
            .lock()
            .map(|paths| paths.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone());
        for path in paths
        {
            let _ = fs::remove_dir_all(path);
        }
    }

    {
        let mut paths = PATHS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !paths.iter().any(|known| known == path)
        {
            paths.push(path.to_path_buf());
        }
    }
    REGISTER.call_once(|| {
        // SAFETY: `remove_registered` is a plain `extern "C"` function that
        // lives for the whole process; the C runtime calls it once at exit.
        unsafe
        {
            register_atexit(remove_registered);
        }
    });
}

/// Unwrap a fixture value or fail the test with the fixture context.
pub(crate) trait FixtureValue<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped;
}

impl<Unwrapped, Failure: std::fmt::Debug> FixtureValue<Unwrapped> for Result<Unwrapped, Failure>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Ok(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            Err(err) => unreachable!("{what}: {err:?}"),
        };
    }
}

impl<Unwrapped> FixtureValue<Unwrapped> for Option<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Some(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            None => unreachable!("{what}"),
        };
    }
}
