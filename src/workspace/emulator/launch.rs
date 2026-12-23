//! Starting a registered emulator with a validated state and recording the launch session.

use super::{Serialize, Path, DryRun, AppError, state_directory, read_emulator_profiles, safe_name, inspect_artifact, OsStr, sha256_file, Command, ErrorContext, unix_now, fs, write_text_atomic};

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

/// Validate a state and start its registered emulator.
// multi-match-resolution: emulator profile selection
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
    let profile = if let Some(id) = profile_id
    {
        let wanted = safe_name(id);
        let matches: Vec<super::EmulatorProfile> = profiles
            .into_iter()
            .filter(|profile| return profile.id == wanted)
            .collect();
        if matches.len() > 1
        {
            return Err(AppError::Usage(format!(
                "emulator profile `{wanted}` is registered more than once"
            )));
        }
        matches.into_iter().next().ok_or_else(|| {
            return AppError::Usage(format!("no emulator profile named `{id}`"));
        })?
    }
    else
    {
        let [only] = profiles.as_slice() else {
            return Err(AppError::Usage(
                "several emulator profiles are registered; pass --profile".to_string(),
            ));
        };
        only.clone()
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
