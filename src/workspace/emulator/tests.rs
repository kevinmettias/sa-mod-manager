use super::*;
use super::profile_store::emulator_store_path;
use std::io::Write;

/// An emulator handshake waits five seconds, polling every 20 ms.
#[cfg(test)]
const HANDSHAKE_TIMEOUT_SECS: u64 = 5;
#[cfg(test)]
const POLL_INTERVAL_MS: u64 = 20;

#[test]
fn registration_round_trips_and_requires_an_executable()
{
    let root = test_fixture("register");
    let executable = root.join("emulator.exe");
    fs::write(&executable, b"exe").fixture("write executable");
    let profile = register_emulator(
        &root,
        EmulatorProfile {
            id: "pcsx2".to_string(),
            core_id: "pcsx2".to_string(),
            executable: executable.display().to_string(),
            arguments: vec!["-state".to_string(), "{state}".to_string()],
            notes: Vec::new(),
        },
    )
    .fixture("register");
    assert!(profile.is_passing_state());
    let profiles = read_emulator_profiles(&state_directory(&root));
    assert_eq!(profiles.len(), 1);
    let error = register_emulator(
        &root,
        EmulatorProfile {
            id: "missing".to_string(),
            core_id: "pcsx2".to_string(),
            executable: root.join("missing.exe").display().to_string(),
            ..Default::default()
        },
    )
    .expect_err("missing executable is refused");
    assert!(error.to_string().contains("does not exist"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn registering_an_emulator_never_replaces_a_store_it_could_not_read()
{
    // An unreadable emulator store reads as empty, so registering one
    // emulator wrote just that one over every registered emulator.
    let root = test_fixture("register-unreadable");
    let executable = root.join("emulator.exe");
    fs::write(&executable, b"exe").fixture("write executable");
    let state = state_directory(&root);
    fs::create_dir_all(&state).fixture("create state");
    let path = emulator_store_path(&state);
    let damaged = "{\"version\":1,\"profiles\":[{\"id\":\"keep\",\"core_id\":\"pcsx2\"},]}";
    fs::write(&path, damaged).fixture("write damaged store");

    let registered = register_emulator(
        &root,
        EmulatorProfile {
            id: "pcsx2".to_string(),
            core_id: "pcsx2".to_string(),
            executable: executable.display().to_string(),
            ..Default::default()
        },
    );

    assert!(registered.is_err(), "the registration is refused, not written over the store");
    assert_eq!(fs::read_to_string(&path).fixture("read store"), damaged);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_validated_pcsx2_state_launches_dry_run_with_its_path()
{
    let root = test_fixture("launch");
    let executable = root.join("emulator.exe");
    fs::write(&executable, b"exe").fixture("write executable");
    register_emulator(
        &root,
        EmulatorProfile {
            id: "pcsx2".to_string(),
            core_id: "pcsx2".to_string(),
            executable: executable.display().to_string(),
            arguments: vec!["-state".to_string(), "{state}".to_string()],
            notes: Vec::new(),
        },
    )
    .fixture("register");
    let state = root.join("slot.p2s");
    let file = fs::File::create(&state).fixture("create state");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("PCSX2 Savestate Version.id", options)
        .fixture("marker");
    zip.write_all(b"2.0").fixture("marker body");
    zip.start_file("eeMemory.bin", options).fixture("memory");
    zip.write_all(b"memory").fixture("memory body");
    zip.finish().fixture("finish state");
    let report = launch_emulator_state(&root, &state, None, DryRun::Check).fixture("dry run");
    assert!(report.state_loaded);
    let [flag, state_argument, ..] = report.arguments.as_slice() else
    {
        panic!("expected `-state <file>` arguments, got {:?}", report.arguments);
    };
    assert_eq!(flag, "-state");
    assert_eq!(state_argument, &state.display().to_string());
    assert_eq!(report.pid, None);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
#[cfg(windows)]
fn a_registered_emulator_is_started_with_the_validated_state()
{
    use std::time::{Duration, Instant};

    let root = test_fixture("spawn");
    let executable = env::var_os("ComSpec")
        .fixture("the command interpreter is present")
        .to_string_lossy()
        .to_string();
    let marker = root.join("launched.txt");
    register_emulator(
        &root,
        EmulatorProfile {
            id: "pcsx2".to_string(),
            core_id: "pcsx2".to_string(),
            executable,
            arguments: vec![
                "/C".to_string(),
                format!("echo {{state}}>{}", marker.display()),
            ],
            notes: Vec::new(),
        },
    )
    .fixture("register");
    let state = root.join("slot.p2s");
    let file = fs::File::create(&state).fixture("create state");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("PCSX2 Savestate Version.id", options)
        .fixture("marker");
    zip.write_all(b"2.0").fixture("marker body");
    zip.start_file("eeMemory.bin", options).fixture("memory");
    zip.write_all(b"memory").fixture("memory body");
    zip.finish().fixture("finish state");

    let report = launch_emulator_state(&root, &state, None, DryRun::Apply).fixture("spawn the emulator");

    assert!(!report.dry_run);
    assert!(report.pid.is_some(), "a spawned emulator has a process id");
    assert!(report.state_loaded, "the state path was passed");
    assert!(
        !report.state_sha256.is_empty(),
        "the launch records the state identity"
    );
    let session = PathBuf::from(report.session.fixture("the launch record was written"));
    assert!(session.is_file(), "the emulator session record exists");
    let session_text = fs::read_to_string(&session).fixture("read the session record");
    assert!(session_text.contains(&report.state_sha256));
    // `echo …>` creates the marker before it writes to it, so wait for
    // the content, not just the file: reading on first sight raced the
    // write and saw an empty file.
    let deadline = Instant::now() + Duration::from_secs(HANDSHAKE_TIMEOUT_SECS);
    let mut landed = String::new();
    while Instant::now() < deadline
    {
        landed = fs::read_to_string(&marker).unwrap_or_default();
        if !landed.trim().is_empty()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(POLL_INTERVAL_MS)); // flakiness: allow: the sleep lets the emulator's poll interval elapse before the assertion reads its state
    }
    assert!(
        landed.to_ascii_lowercase().contains("slot.p2s"),
        "the process was started with the validated state: {landed}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn opaque_states_are_refused()
{
    let root = test_fixture("opaque");
    let executable = root.join("emulator.exe");
    fs::write(&executable, b"exe").fixture("write executable");
    register_emulator(
        &root,
        EmulatorProfile {
            id: "pcsx2".to_string(),
            core_id: "pcsx2".to_string(),
            executable: executable.display().to_string(),
            arguments: Vec::new(),
            notes: Vec::new(),
        },
    )
    .fixture("register");
    let state = root.join("slot.p2s");
    fs::write(&state, b"not a pcsx2 zip").fixture("write state");
    let error = launch_emulator_state(&root, &state, None, DryRun::Check)
        .expect_err("opaque state is refused");
    assert!(error.to_string().contains("not a validated emulator state"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn test_fixture(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-emulator-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).fixture("remove old fixture");
    }
    fs::create_dir_all(&root).fixture("create fixture");
    return root;
}

#[test]
fn emulator_launch_refuses_duplicate_profile_ids()
{
    let root = test_fixture("duplicate_profile");
    let state_root = state_directory(&root);
    fs::create_dir_all(&state_root).expect("create state directory");
    let profile = serde_json::json!({
        "id": "same",
        "core_id": "pcsx2",
        "executable": "emulator.exe",
        "arguments": [],
        "notes": [],
    });
    fs::write(
        emulator_store_path(&state_root),
        serde_json::json!({"version": 1, "profiles": [profile, profile]}).to_string(),
    )
    .expect("write duplicate profiles");
    let error = launch_emulator_state(
        &root,
        &root.join("state-file"),
        Some("same"),
        DryRun::Check,
    )
    .expect_err("duplicate profile ids are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    fs::remove_dir_all(&root).expect("remove the fixture");
}
