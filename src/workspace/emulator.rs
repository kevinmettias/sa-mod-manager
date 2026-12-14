//! A launchable integration for an external emulator whose state the manager
//! has validated.
//!
//! The manager does not emulate a console. It starts a registered emulator with
//! a validated state path when the registration supplies a `{state}` argument,
//! and always records the state identity and launch as experiment evidence.
//! PCSX2 `.p2s` is the first validated state format.
use crate::prelude::*;

/// An emulator handshake waits five seconds, polling every 20 ms.
#[cfg(test)]
const HANDSHAKE_TIMEOUT_SECS: u64 = 5;
#[cfg(test)]
const POLL_INTERVAL_MS: u64 = 20;

const EMULATOR_STORE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct EmulatorProfile
{
    /// Stable id (`pcsx2`, `dolphin`, ...).
    pub(crate) id: String,
    /// Core/system id the state validator reports (`pcsx2`, `dolphin`, ...).
    pub(crate) core_id: String,
    pub(crate) executable: String,
    /// Arguments; `{state}`, `{state_name}` and `{state_dir}` are expanded.
    pub(crate) arguments: Vec<String>,
    pub(crate) notes: Vec<String>,
}

impl Default for EmulatorProfile
{
    fn default() -> Self
    {
        return Self {
            id: String::new(),
            core_id: String::new(),
            executable: String::new(),
            arguments: Vec::new(),
            notes: Vec::new(),
        };
    }
}

impl EmulatorProfile
{
    pub(crate) fn is_passing_state(&self) -> bool
    {
        return self
            .arguments
            .iter()
            .any(|argument| argument.contains("{state}"));
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct EmulatorStore
{
    version: u32,
    profiles: Vec<EmulatorProfile>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EmulatorCandidate
{
    pub(crate) core_id: String,
    pub(crate) executable: String,
    pub(crate) source: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EmulatorLaunchReport
{
    pub(crate) profile: String,
    pub(crate) core_id: String,
    pub(crate) executable: String,
    pub(crate) arguments: Vec<String>,
    pub(crate) state: String,
    pub(crate) state_sha256: String,
    pub(crate) state_loaded: bool,
    pub(crate) dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

pub(crate) fn read_emulator_profiles(state_root: &Path) -> Vec<EmulatorProfile>
{
    let Ok(text) = read_capped(&emulator_store_path(state_root), MAX_CONTROL_FILE_BYTES)
    else
    {
        return Vec::new();
    };
    return serde_json::from_str::<EmulatorStore>(&text)
        .map(|store| store.profiles)
        .unwrap_or_default();
}

pub(crate) fn register_emulator(
    game_root: &Path,
    profile: EmulatorProfile,
) -> Result<EmulatorProfile, AppError>
{
    let id = safe_name(&profile.id);
    if id.is_empty() || id == "unnamed"
    {
        return Err(AppError::Usage(
            "emulator profile needs a non-empty id".to_string(),
        ));
    }
    if profile.core_id.trim().is_empty()
    {
        return Err(AppError::Usage(
            "emulator profile needs a core id (for example pcsx2)".to_string(),
        ));
    }
    let executable = PathBuf::from(profile.executable.trim());
    if !executable.is_file()
    {
        return Err(AppError::Usage(format!(
            "emulator executable does not exist: {}",
            executable.display()
        )));
    }
    let state_root = state_directory(game_root);
    let mut profiles = read_emulator_profiles(&state_root);
    profiles.retain(|existing| existing.id != id);
    profiles.push(EmulatorProfile {
        id: id.clone(),
        core_id: profile.core_id.trim().to_ascii_lowercase(),
        executable: executable.display().to_string(),
        arguments: profile.arguments,
        notes: profile.notes,
    });
    profiles.sort_by(|left, right| left.id.cmp(&right.id));
    write_emulator_profiles(&state_root, &profiles)?;
    return profiles
        .into_iter()
        .find(|profile| profile.id == id)
        .ok_or_else(|| AppError::Tool("registered emulator profile disappeared".to_string()));
}

fn write_emulator_profiles(
    state_root: &Path,
    profiles: &[EmulatorProfile],
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(game_root, "emulators", StateWriteKind::Routine)?;
    }
    crate::reporting::ensure_store_replaceable::<EmulatorStore>(
        &emulator_store_path(state_root),
        MAX_CONTROL_FILE_BYTES,
        "emulator profiles",
    )?;
    let store = EmulatorStore {
        version: EMULATOR_STORE_VERSION,
        profiles: profiles.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&store)
        .map_err(|err| AppError::Usage(format!("serialize emulator profiles: {err}")))?;
    text.push('\n');
    return write_text_atomic(&emulator_store_path(state_root), &text);
}

/// Common installed-emulator locations. Detection is read-only and never
/// launches anything.
pub(crate) fn detect_emulators() -> Vec<EmulatorCandidate>
{
    let mut candidates = Vec::new();
    for (env, core) in [
        ("PCSX2_PATH", "pcsx2"),
        ("DOLPHIN_PATH", "dolphin"),
        ("RETROARCH_PATH", "retroarch"),
    ]
    {
        if let Some(value) = std::env::var_os(env)
        {
            let path = PathBuf::from(value);
            if path.is_file()
            {
                candidates.push(EmulatorCandidate {
                    core_id: core.to_string(),
                    executable: path.display().to_string(),
                    source: format!("${env}"),
                });
            }
        }
    }
    let mut roots = Vec::new();
    for variable in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"]
    {
        if let Some(value) = std::env::var_os(variable)
        {
            roots.push(PathBuf::from(value));
        }
    }
    for root in roots
    {
        for (relative, core) in [
            (r"Programs\PCSX2\pcsx2-qt.exe", "pcsx2"),
            (r"Programs\PCSX2\pcsx2.exe", "pcsx2"),
            (r"PCSX2\pcsx2-qt.exe", "pcsx2"),
            (r"Dolphin\Dolphin.exe", "dolphin"),
            (r"RetroArch\retroarch.exe", "retroarch"),
        ]
        {
            let path = root.join(relative);
            if path.is_file()
            {
                candidates.push(EmulatorCandidate {
                    core_id: core.to_string(),
                    executable: path.display().to_string(),
                    source: "common install path".to_string(),
                });
            }
        }
    }
    candidates.sort_by(|left, right| {
        left.core_id
            .cmp(&right.core_id)
            .then_with(|| left.executable.cmp(&right.executable))
    });
    candidates.dedup_by(|left, right| left.executable.eq_ignore_ascii_case(&right.executable));
    return candidates;
}

/// Validate a state and start its registered emulator.
pub(crate) fn launch_emulator_state(
    game_root: &Path,
    state: &Path,
    profile_id: Option<&str>,
    dry_run: DryRun,
) -> Result<EmulatorLaunchReport, AppError>
{
    let dry_run = dry_run.is_check();
    let state_root = state_directory(game_root);
    let profiles = read_emulator_profiles(&state_root);
    if profiles.is_empty()
    {
        return Err(AppError::Usage(
            "no emulator profiles are registered; run `emulator register`".to_string(),
        ));
    }
    let profile = match profile_id
    {
        Some(id) =>
        {
            let wanted = safe_name(id);
            profiles
                .into_iter()
                .find(|profile| profile.id == wanted)
                .ok_or_else(|| {
                    AppError::Usage(format!("no emulator profile named `{id}`"))
                })?
        }
        None if profiles.len() == 1 => profiles[0].clone(),
        None =>
        {
            return Err(AppError::Usage(
                "several emulator profiles are registered; pass --profile".to_string(),
            ));
        }
    };
    let inspection = inspect_artifact("emulator", None, state)?;
    if inspection.kind != "emulator-state" || !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "state {} is not a validated emulator state: {}",
            state.display(),
            inspection.notes.join("; ")
        )));
    }
    if let Some(core) = inspection.emulator.as_ref().and_then(|state| state.core.as_deref())
        && !core.eq_ignore_ascii_case(&profile.core_id)
    {
        return Err(AppError::Usage(format!(
            "state core `{core}` does not match emulator profile `{}` (core {})",
            profile.id, profile.core_id
        )));
    }
    let state_name = state
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("state");
    let state_dir = state
        .parent()
        .map(|parent| parent.display().to_string())
        .unwrap_or_default();
    let arguments: Vec<String> = profile
        .arguments
        .iter()
        .map(|argument| {
            argument
                .replace("{state}", &state.display().to_string())
                .replace("{state_name}", state_name)
                .replace("{state_dir}", &state_dir)
        })
        .collect();
    let state_sha256 = sha256_file(state)?;
    let mut report = EmulatorLaunchReport {
        profile: profile.id.clone(),
        core_id: profile.core_id.clone(),
        executable: profile.executable.clone(),
        arguments,
        state: state.display().to_string(),
        state_sha256,
        state_loaded: profile.is_passing_state(),
        dry_run,
        pid: None,
        session: None,
        notes: Vec::new(),
    };
    if !report.state_loaded
    {
        report.notes.push(
            "state was validated and associated but not passed to the emulator; add a {state} \
             argument in `emulator register` if this emulator accepts a state path"
                .to_string(),
        );
    }
    if dry_run
    {
        return Ok(report);
    }
    let mut command = Command::new(&profile.executable);
    command.args(&report.arguments);
    if let Some(parent) = Path::new(&profile.executable).parent()
    {
        command.current_dir(parent);
    }
    let child = command
        .spawn()
        .with_context(|| format!("launch emulator {}", profile.executable))?;
    report.pid = Some(child.id());
    let session_id = format!("emulator-{}-{}", unix_now(), child.id());
    let record = serde_json::json!({
        "version": 1,
        "id": session_id,
        "profile": report.profile,
        "core_id": report.core_id,
        "executable": report.executable,
        "arguments": report.arguments,
        "state": report.state,
        "state_sha256": report.state_sha256,
        "pid": child.id(),
        "started_unix": unix_now(),
    });
    let sessions = state_root.join("emulator-sessions");
    fs::create_dir_all(&sessions)?;
    let path = sessions.join(format!("{session_id}.json"));
    write_text_atomic(
        &path,
        &format!(
            "{}\n",
            serde_json::to_string_pretty(&record)
                .map_err(|err| AppError::Tool(format!("serialize emulator session: {err}")))?
        ),
    )?;
    report.session = Some(path.display().to_string());
    return Ok(report);
}

fn emulator_store_path(state_root: &Path) -> PathBuf
{
    return state_root.join("emulators.json");
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::io::Write;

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
        assert_eq!(report.arguments[0], "-state");
        assert_eq!(report.arguments[1], state.display().to_string());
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
}
