use super::*;

/// Fixture values: the artifact under judgment is what these name.
const SAMPLE_ARRIVALS: usize = 2;
const SAMPLE_DURATION_MILLIS: u64 = 1000;
const SAMPLE_ENTRY_BYTES: u64 = 16;
const SAMPLE_MEMORY_BYTES: u64 = 128;

#[test]
fn validates_a_canonical_trace_and_rejects_a_broken_one()
{
    let root = test_fixture("trace");
    let path = root.join("run.toml");
    fs::write(&path, TRACE_TOML).fixture("trace");
    let report = inspect_artifact("input-lab", None, &path).fixture("inspect");
    assert!(report.valid, "{:?}", report.notes);
    assert_eq!(report.kind, "input-trace", "{:?}", report.notes);
    let trace = report.trace.fixture("summary");
    assert_eq!(trace.profile, "Gamepad");
    assert_eq!(trace.arrivals, SAMPLE_ARRIVALS);
    assert_eq!(trace.sticks, 1);
    assert_eq!(trace.duration_millis, Some(SAMPLE_DURATION_MILLIS));

    let backwards = TRACE_TOML.replace("\"1000000000\"", "\"50000000\"");
    fs::write(&path, backwards).fixture("backwards");
    let report = inspect_artifact("input-lab", Some("xvpe-input-trace"), &path)
        .fixture("inspect");
    assert!(!report.valid);
    assert!(report.notes.iter().any(|note| note.contains("backwards")));

    let out_of_range = TRACE_TOML.replace("horizontal = 0.5", "horizontal = 4.0");
    fs::write(&path, out_of_range).fixture("out of range");
    let report = inspect_artifact("input-lab", None, &path).fixture("inspect");
    assert!(!report.valid);
    assert!(report.notes.iter().any(|note| note.contains("outside -1..=1")));

    let opaque = root.join("legacy.json");
    fs::write(&opaque, br#"{"events":[]}"#).fixture("legacy");
    let report = inspect_artifact("input-lab", None, &opaque).fixture("inspect");
    assert!(report.valid, "an existing opaque recording is still evidence");
    assert_eq!(report.kind, "opaque");
    assert!(report.notes.iter().any(|note| note.contains("opaque")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

const TRACE_TOML: &str = r#"
profile = "Gamepad"

[[arrivals]]
at = "100000000"

[arrivals.token]
Jump = {}
phase = "pressed"
origin = "observed"

[[arrivals]]
at = "1000000000"

[arrivals.token]
Fire = {}

[[sticks]]
side = "Left"
horizontal = 0.5
vertical = 0.0
at = "500000000"
"#;

#[test]
fn validates_emulator_state_identity_without_interpreting_it()
{
    use std::io::Write;
    let root = test_fixture("state");
    let path = root.join("game.p2s");
    let file = fs::File::create(&path).fixture("state file");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    writer
        .start_file("PCSX2 Savestate Version.id", options)
        .fixture("version entry");
    writer.write_all(b"2.0").fixture("version");
    writer
        .start_file("eeMemory.bin", options)
        .fixture("memory entry");
    writer.write_all(&[0u8; SAMPLE_ENTRY_BYTES as usize]).fixture("memory");
    writer.finish().fixture("finish zip");
    let report = inspect_artifact("emulator", None, &path).fixture("inspect");
    assert!(report.valid, "{:?}", report.notes);
    assert_eq!(report.kind, "emulator-state");
    assert_eq!(report.format.as_deref(), Some("pcsx2-p2s"));
    let state = report.emulator.fixture("state");
    assert!(state.bytes > 0);
    assert_eq!(state.container.as_deref(), Some("zip"));
    assert_eq!(state.core.as_deref(), Some("pcsx2"));
    assert_eq!(state.entries, Some(SAMPLE_ARRIVALS));
    assert_eq!(
        state.version_marker.as_deref(),
        Some("PCSX2 Savestate Version.id")
    );
    assert_eq!(state.state_version.as_deref(), Some("2.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(
        state
            .layout_sha256
            .as_deref()
            .is_some_and(|hash| hash.starts_with("sha256:"))
    );
    assert!(
        state
            .memory_entries
            .iter()
            .any(|entry| entry.name == "eeMemory.bin" && entry.bytes == SAMPLE_ENTRY_BYTES)
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("validated PCSX2"))
    );
    fs::write(
        root.join("game.p2s.context.json"),
        r#"{"version":1,"core_id":"pcsx2","core_version":"2.0","system":"ps2","image_sha256":"sha256:image","config_sha256":"sha256:config","determinism":"strict"}"#,
    )
    .fixture("context");
    let report = inspect_artifact("emulator", None, &path).fixture("inspect");
    assert!(report.valid);
    let context = report.emulator_context.fixture("context");
    assert_eq!(context.core_id, "pcsx2");
    assert_eq!(context.image_sha256.as_deref(), Some("sha256:image"));
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("emulator context"))
    );
    fs::write(
        root.join("game.p2s.context.json"),
        r#"{"version":9,"core_id":"pcsx2"}"#,
    )
    .fixture("bad context");
    let report = inspect_artifact("emulator", None, &path).fixture("inspect");
    assert!(!report.valid);

    // A renamed file is not a PCSX2 state: the marker inside the ZIP is what
    // identifies the format.
    let fake = root.join("fake.p2s");
    fs::write(&fake, vec![0u8; SAMPLE_MEMORY_BYTES as usize]).fixture("fake state");
    let report = inspect_artifact("emulator", None, &fake).fixture("inspect");
    assert!(!report.valid);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("does not open as one"))
    );
    // A caller-declared name cannot bypass the identity the extension
    // carries: a .p2s is still required to be a PCSX2 container.
    let report = inspect_artifact("emulator", Some("custom-state"), &fake)
        .fixture("inspect");
    assert!(!report.valid, "{:?}", report.notes);

    let empty = root.join("empty.sav");
    fs::write(&empty, b"").fixture("empty");
    let report = inspect_artifact("emulator", Some("generic-savestate"), &empty)
        .fixture("inspect");
    assert!(!report.valid);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn test_fixture(name: &str) -> PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-artifact-inspect-{}-{}-{name}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("fixture");
    return root;
}
