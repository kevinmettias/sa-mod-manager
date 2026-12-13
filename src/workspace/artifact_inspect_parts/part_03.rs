
/// Validate an artifact without modifying or copying it.
pub(crate) fn inspect_artifact(
    provider: &str,
    declared_format: Option<&str>,
    path: &Path,
) -> Result<ArtifactInspection, AppError>
{
    let provider = provider.trim().to_ascii_lowercase();
    let declared = normalized_value(declared_format);
    let mut notes = Vec::new();
    let mut format = declared.clone();
    let mut kind = "opaque".to_string();
    let mut valid = true;
    let mut trace = None;
    let mut emulator = None;
    let mut emulator_context = None;

    if path.is_dir()
    {
        kind = "directory".to_string();
        notes.push("directory artifact: hashed as a tree, not format-validated".to_string());
    }
    else if provider == "emulator"
    {
        kind = "emulator-state".to_string();
        let inspection = inspect_emulator(path, declared.as_deref(), &mut notes);
        format = inspection.format;
        valid &= inspection.valid;
        emulator = inspection.summary;
        match read_emulator_context(path, &mut notes)
        {
            Ok(Some(context)) => emulator_context = Some(context),
            Ok(None) =>
            {
                notes.push(
                    "no emulator context sidecar; core version, guest image, configuration and determinism are unknown"
                        .to_string(),
                );
            }
            Err(()) =>
            {
                valid = false;
            }
        }
    }
    else if provider == "input-lab" || provider == "xvpe"
    {
        let extension_trace = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("toml")
                    || extension.eq_ignore_ascii_case("json")
            });
        let must_be_trace = is_trace_format(declared.as_deref());
        let inspect_as_trace = must_be_trace || (declared.is_none() && extension_trace);
        let metadata = fs::metadata(path)?;
        if metadata.len() > MAX_TRACE_BYTES
        {
            if must_be_trace
            {
                notes.push(format!(
                    "input trace is {} bytes, above the {MAX_TRACE_BYTES}-byte bound",
                    metadata.len()
                ));
                valid = false;
            }
            else
            {
                notes.push(format!(
                    "artifact is {} bytes, too large to inspect as an input trace",
                    metadata.len()
                ));
            }
        }
        else if inspect_as_trace
        {
            let bytes = fs::read(path)
                .with_context(|| format!("read input trace {}", path.display()))?;
            let mut trace_notes = Vec::new();
            let parsed = parse_trace(&bytes, &mut trace_notes);
            let summary = parsed.summary;
            let looks_like = parsed.looks_like_input_trace;
            if summary.is_some()
            {
                kind = "input-trace".to_string();
                format = Some(
                    declared
                        .clone()
                        .unwrap_or_else(|| "xvpe-input-trace".to_string()),
                );
                trace = summary;
                notes.extend(trace_notes);
            }
            else if must_be_trace || looks_like
            {
                valid = false;
                notes.extend(trace_notes);
                notes.push(format!(
                    "declared {} trace does not match the canonical InputTrace contract",
                    declared.as_deref().unwrap_or("input")
                ));
            }
            else
            {
                notes.extend(trace_notes);
                notes.push(
                    "artifact is not structured as an InputTrace; treating it as an opaque recording"
                        .to_string(),
                );
            }
        }
        else
        {
            notes.push(format!(
                "artifact is linked as provider `{provider}` with format `{}`; no format validation was applied",
                declared.as_deref().unwrap_or("unspecified")
            ));
        }
    }
    else
    {
        notes.push(format!(
            "no format validator for provider `{provider}`; the artifact is hashed and stored as evidence only"
        ));
    }
    return Ok(ArtifactInspection {
        path: path.display().to_string(),
        provider,
        format,
        kind,
        valid,
        trace,
        emulator,
        emulator_context,
        notes,
    });
}

fn inspect_emulator(
    path: &Path,
    declared: Option<&str>,
    notes: &mut Vec<String>,
) -> EmulatorInspection
{
    let metadata = match fs::metadata(path)
    {
        Ok(metadata) => metadata,
        Err(err) =>
        {
            notes.push(format!("cannot read emulator state metadata: {err}"));
            return EmulatorInspection { format: None, valid: false, summary: None };
        }
    };
    if !metadata.is_file()
    {
        notes.push("emulator state is not a regular file".to_string());
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    let bytes = metadata.len();
    if bytes == 0
    {
        notes.push("emulator state is empty".to_string());
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    if bytes > MAX_EMULATOR_STATE_BYTES
    {
        notes.push(format!(
            "emulator state is {bytes} bytes, above the {MAX_EMULATOR_STATE_BYTES}-byte inspection bound"
        ));
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    let inferred = emulator_format_from_extension(path);
    let format = declared
        .map(str::to_string)
        .or_else(|| inferred.clone());
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if declared.is_some() && inferred.is_some() && declared != inferred.as_deref()
    {
        notes.push(format!(
            "declared format `{}` does not match the `{}` extension; storing the declared format",
            declared.unwrap_or_default(),
            inferred.as_deref().unwrap_or_default()
        ));
    }
    let container = container_name(path);
    let mut core = None;
    let mut entries = None;
    let mut version_marker = None;
    let mut state_version = None;
    let mut layout_sha256 = None;
    let mut memory_entries = Vec::new();
    let mut valid = true;
    let pcsx2_shape = format.as_deref() == Some("pcsx2-p2s")
        || inferred.as_deref() == Some("pcsx2-p2s");
    if pcsx2_shape
    {
        match inspect_pcsx2_state(path, notes)
        {
            Ok(state) => apply_pcsx2_summary(
                state,
                Pcsx2Slots {
                    core: &mut core,
                    entries: &mut entries,
                    version_marker: &mut version_marker,
                    state_version: &mut state_version,
                    layout_sha256: &mut layout_sha256,
                    memory_entries: &mut memory_entries,
                },
            ),
            Err(()) =>
            {
                valid = false;
            }
        }
    }
    notes.push(
        "emulator state is opaque machine state; the manager records its identity and format but does not interpret or restore it"
            .to_string(),
    );
    return EmulatorInspection {
        format,
        valid,
        summary: Some(EmulatorStateSummary {
            bytes,
            container,
            core,
            entries,
            version_marker,
            state_version,
            layout_sha256,
            memory_entries,
        }),
    };
}

#[cfg(test)]
mod tests
{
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
}
