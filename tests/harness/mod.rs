//! Shared fixtures for the smoke-test binaries: a temporary game root, the real
//! manager binary and writers for profiles, mod configs and zip packages.

// Each smoke-test binary compiles this module and uses a different subset, so a
// helper unused in one crate is still used by another.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub fn binary() -> &'static str
{
    return env!("CARGO_BIN_EXE_sa-mod-manager");
}

/// The shared-log folder every manager command in this test process writes to.
fn test_log_root() -> &'static Path
{
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    return ROOT
        .get_or_init(|| {
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-smoke-logs-{}",
                std::process::id()
            ));
            fs::create_dir_all(&root).expect("create smoke log root");
            remove_at_exit(&root);
            return root;
        })
        .as_path();
}

/// The settings folder of every manager command in this test process.
pub fn test_settings_root() -> &'static Path
{
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    return ROOT
        .get_or_init(|| {
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-smoke-settings-{}",
                std::process::id()
            ));
            fs::create_dir_all(&root).expect("create smoke settings root");
            remove_at_exit(&root);
            return root;
        })
        .as_path();
}

fn state_backup_root() -> &'static Path
{
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    return ROOT
        .get_or_init(|| {
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-smoke-state-backups-{}",
                std::process::id()
            ));
            fs::create_dir_all(&root).expect("create smoke backup root");
            remove_at_exit(&root);
            return root;
        })
        .as_path();
}

/// Remove `path` when this test process exits. A test binary has no teardown
/// hook, so the backup folder every test of one process shares was left behind
/// by each run. The C runtime's exit handlers run once the harness has
/// finished every test, whether they passed or failed.
pub fn remove_at_exit(path: &Path)
{
    static PATHS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    static REGISTER: std::sync::Once = std::sync::Once::new();

    unsafe extern "C"
    {
        fn atexit(callback: extern "C" fn()) -> i32;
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
            atexit(remove_registered);
        }
    });
}

/// A program without the settings of whoever runs the tests. With the folder of
/// a real game among them, a test would write into that game.
pub fn command_of(program: &str) -> Command
{
    let mut command = Command::new(program);
    const PREFIX: &str = "SA_MOD_MANAGER_";
    // Where the archiver is, which no test can know.
    const KEPT: &str = "SA_MOD_MANAGER_7Z";
    for name in std::env::vars_os().filter_map(|(name, _)| return name.into_string().ok())
    {
        let name = name.to_ascii_uppercase();
        if name.starts_with(PREFIX) && name != KEPT
        {
            command.env_remove(name);
        }
    }
    return command;
}

/// The manager, kept away from the settings, logs and saves of whoever runs the tests.
pub fn manager_command(root: &Path) -> Command
{
    let mut command = command_of(binary());
    command.current_dir(root);
    command.env("SA_MOD_MANAGER_STATE_BACKUP_ROOT", state_backup_root());
    // Failed commands are expected here; their shared log entries must not
    // reach the owner's real log folder.
    command.env("SA_MOD_MANAGER_LOG_DIR", test_log_root());
    // Nor may the locks and records of save folders reach the owner's settings.
    command.env("APPDATA", test_settings_root());
    // Imports must not reach a real Nexus/GitHub host in tests.
    command.env("SA_MOD_MANAGER_NO_METADATA_FETCH", "1");
    return command;
}

pub fn temp_root(name: &str) -> PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-smoke-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).expect("clear fixture");
    }
    remove_at_exit(&root);
    fs::create_dir_all(&root).expect("create fixture");
    return root;
}

pub fn run(root: &Path, args: &[&str]) -> Output
{
    let mut command = manager_command(root);
    command.args(args);
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        output.status.success(),
        "command {:?} failed\nstdout:\n{}\nstderr:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    return output;
}

/// Run a command with extra environment variables.
pub fn run_with_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Output
{
    let mut command = manager_command(root);
    command.args(args);
    for (name, value) in env
    {
        command.env(name, value);
    }
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        output.status.success(),
        "command {:?} failed\nstdout:\n{}\nstderr:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    return output;
}

/// Run a command expected to fail, with extra environment variables.
pub fn run_failing_with_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Output
{
    let mut command = manager_command(root);
    command.args(args);
    for (name, value) in env
    {
        command.env(name, value);
    }
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        !output.status.success(),
        "command {:?} unexpectedly succeeded\nstdout:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout)
    );
    return output;
}

/// Run a command that is expected to be refused, returning its output so the
/// test can assert on the explanation. A command that unexpectedly succeeds is
/// a test failure, not a silent pass.
pub fn run_failing(root: &Path, args: &[&str]) -> Output
{
    let mut command = manager_command(root);
    command.args(args);
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        !output.status.success(),
        "command {:?} unexpectedly succeeded\nstdout:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout)
    );
    return output;
}

pub fn latest_journal(root: &Path) -> PathBuf
{
    let journals = root.join(".sa-mod-manager").join("journals");
    let mut paths: Vec<PathBuf> = fs::read_dir(&journals)
        .expect("read journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("journal"))
        .collect();
    paths.sort_by_key(|path| journal_created(path));
    return paths.pop().expect("a journal was written");
}

/// When a journal was written, which orders runs: two prepared in one second
/// share a name stem, and the later one's `-1` sorts first by name.
pub fn journal_created(journal: &Path) -> Option<std::time::SystemTime>
{
    return fs::metadata(journal)
        .and_then(|metadata| metadata.created().or_else(|_| metadata.modified()))
        .ok();
}

pub fn write_profile(root: &Path, name: &str, mod_id: &str, config: &Path)
{
    write_profile_with_skip(root, name, mod_id, config, &[]);
}

pub fn write_profile_with_skip(
    root: &Path,
    name: &str,
    mod_id: &str,
    config: &Path,
    skip_files: &[&str],
)
{
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let mut document = serde_json::json!({
        "version": 1,
        "name": name,
        "game_root": root.display().to_string(),
        "mods": [{
            "id": mod_id,
            "enabled": true,
            "load_order": 100,
            "config": config.display().to_string(),
        }]
    });
    if !skip_files.is_empty()
    {
        document
            .as_object_mut()
            .expect("the profile document is a JSON object")
            .insert("skip_files".to_string(), serde_json::json!(skip_files));
    }
    fs::write(
        profiles.join(format!("{name}.json")),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
}

pub fn write_mod_config(
    root: &Path,
    mod_id: &str,
    source: &Path,
    target: &str,
    kind: &str,
)
{
    let dir = root.join(".sa-mod-manager").join("mods").join(mod_id);
    fs::create_dir_all(&dir).expect("create mod dir");
    let document = serde_json::json!({
        "version": 1,
        "id": mod_id,
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{
            "source": "payload",
            "target": target,
            "kind": kind,
            "enabled": true,
            "optional": false
        }]
    });
    fs::write(
        dir.join("mod.json"),
        serde_json::to_string_pretty(&document).expect("serialize mod"),
    )
    .expect("write mod config");
}

pub fn make_payload(source: &Path, file_name: &str)
{
    fs::create_dir_all(source.join("payload")).expect("create source");
    fs::write(source.join("payload").join(file_name), b"payload").expect("write payload");
}

pub fn write_zip(path: &Path, entries: &[(&str, &[u8])])
{
    use std::io::Write;
    let file = fs::File::create(path).expect("create package");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, contents) in entries
    {
        zip.start_file(*name, options).expect("start zip entry");
        zip.write_all(contents).expect("write zip entry");
    }
    zip.finish().expect("finish package");
}

pub fn run_expect_failure(root: &Path, args: &[&str]) -> Output
{
    let mut command = manager_command(root);
    command.args(args);
    let output = command.output().expect("run sa-mod-manager");
    assert!(
        !output.status.success(),
        "command {:?} unexpectedly succeeded\nstdout:\n{}\nstderr:\n{}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    return output;
}

/// A Saints Row 2 .vpp_pc package must be review-gated: no run until approved,
/// then it materializes and cleans up.
pub fn write_two_mod_profile(root: &Path, name: &str, first: &str, second: &str)
{
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let document = serde_json::json!({
        "version": 1,
        "name": name,
        "game_root": root.display().to_string(),
        "mods": [
            {"id": first, "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": second, "enabled": true, "load_order": 1, "config": config.display().to_string()},
        ]
    });
    fs::write(
        profiles.join(format!("{name}.json")),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
}

pub fn write_declared_mod(
    root: &Path,
    id: &str,
    metadata_id: &str,
    requires: &[&str],
)
{
    let dir = root.join(".sa-mod-manager").join("mods").join(id);
    fs::create_dir_all(&dir).expect("create mod dir");
    let dependencies: Vec<serde_json::Value> = requires
        .iter()
        .map(|dependency| {
            serde_json::json!({
                "id": dependency,
                "kind": "requires",
                "mandatory": true,
            })
        })
        .collect();
    let document = serde_json::json!({
        "version": 1,
        "id": id,
        "package": root.join("packages").join(id).display().to_string(),
        "enabled": true,
        "install_roots": [],
        "package_metadata": [{
            "source": "fabric.mod.json",
            "format": "fabric",
            "id": metadata_id,
            "name": metadata_id,
            "version": "1.0.0",
            "dependencies": dependencies
        }]
    });
    fs::write(
        dir.join("mod.json"),
        serde_json::to_string_pretty(&document).expect("serialize mod"),
    )
    .expect("write mod config");
}

