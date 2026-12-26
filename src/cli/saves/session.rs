//! `saves session begin|end|recover|list`: managed save sessions.

use super::{PathBuf, AppError, usage_error, save_roots_for_command, save_root_sources, begin_save_session, BeginSaveSession, print_json_report, end_save_session, LiveSaves, recover_save_sessions, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, safe_name, PROFILE_FLAG_REQUIRES_NAME, list_sessions};

/// The parsed options one save-session subcommand runs on.
pub(in crate::cli) struct SaveSessionCommandOptions
{
    pub(in crate::cli) save_set: Option<String>,
    pub(in crate::cli) revision: Option<String>,
    pub(in crate::cli) profile: Option<String>,
    pub(in crate::cli) session_id: Option<String>,
    pub(in crate::cli) save_roots: Vec<PathBuf>,
    pub(in crate::cli) game_root: PathBuf,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) backend: String,
    pub(in crate::cli) accept_live: bool,
    pub(in crate::cli) allow_cloud: bool,
    /// `Some(true)` keeps the session's saves, `Some(false)` puts the
    /// pre-session saves back, `None` decides by whether the folder held the
    /// set's line.
    pub(in crate::cli) keep_live: Option<bool>,
}

/// One `save_session begin` invocation.
pub(in crate::cli) fn save_session_begin(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let save_set = options.save_set;
    let revision = options.revision;
    let profile = options.profile;
    let _session_id = options.session_id;
    let save_roots = options.save_roots;
    let game_root = options.game_root;
    let json = options.json;
    let backend = options.backend;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;

            let set = save_set
                .as_deref()
                .ok_or_else(|| usage_error("saves session begin needs --set <name>"))?;
            let (roots, adapter, profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let session = begin_save_session(BeginSaveSession {
                game_root: &game_root,
                save_set: set,
                revision: revision.as_deref(),
                profile: &profile_name,
                adapter: adapter.as_deref(),
                backend: &backend,
                roots: &sources,
                accept_external: accept_live,
                allow_cloud,
            })?;
            if json
            {
                print_json_report(&session)?;
                return Ok(());
            }
            println!("session: {}", session.session_id);
            println!("save set: {}", session.save_set);
            println!("revision: {}", session.revision);
            println!("state: {}", session.state);
            for note in &session.notes
            {
                println!("note: {note}");
            }
            return Ok(());

}

/// One `save_session end` invocation.
pub(in crate::cli) fn save_session_end(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let keep_live = options.keep_live;

            let ended = end_save_session(
                &game_root,
                session_id.as_deref(),
                match keep_live
                {
                    Some(true) => LiveSaves::Keep,
                    Some(false) => LiveSaves::Restore,
                    None => LiveSaves::Auto,
                },
            )?;
            if json
            {
                print_json_report(&ended)?;
                return Ok(());
            }
            println!("session: {}", ended.session_id);
            println!("captured revision: {}", ended.captured_revision);
            if let Some(diff) = &ended.save_diff
            {
                println!(
                    "save changes: +{} -{} ~{} ({} unchanged)",
                    diff.added, diff.removed, diff.changed, diff.unchanged
                );
                if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
                {
                    println!(
                        "progress: money {} -> {}, missions {} -> {}",
                        before
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        before
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string())
                    );
                }
            }
            if ended.live_restored
            {
                println!("restored {} live file(s)", ended.restored_files);
            }
            else
            {
                println!("left the save set materialized");
            }
            return Ok(());

}

/// One `save_session recover` invocation.
pub(in crate::cli) fn save_session_recover(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;

            let reports = recover_save_sessions(&game_root)?;
            if json
            {
                print_json_report(&reports)?;
                return Ok(());
            }
            if reports.is_empty()
            {
                println!("no interrupted save session");
            }
            for report in reports
            {
                if !report.finished
                {
                    println!("{}: left open: {}", report.session_id, report.notes.join("; "));
                    continue;
                }
                println!(
                    "{}: restored={} recovered={}{}",
                    report.session_id,
                    report.live_restored,
                    report.recovered_revision.as_deref().unwrap_or("(none)"),
                    if report.notes.is_empty()
                    {
                        String::new()
                    }
                    else
                    {
                        format!(" ({})", report.notes.join("; "))
                    }
                );
            }
            return Ok(());

}

pub(in crate::cli) fn handle_save_session_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves session needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut save_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut backend = "environment".to_string();
    let mut session_id: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut accept_live = false;
    let mut allow_cloud = false;
    // By default a session leaves its saves in place when the save folder
    // held the set's line, so a cloud-save client syncing it sees only real
    // progress. `--keep-live` and `--restore-live` choose either way.
    let mut keep_live = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--keep-live" => keep_live = Some(true),
            "--restore-live" => keep_live = Some(false),
            "--set" => {
                save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--session" => {
                session_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--session needs an id"))?,
                );
            }
            "--backend" => {
                backend = iter
                    .next()
                    .ok_or_else(|| usage_error("--backend needs a name"))?;
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "begin" => save_session_begin(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "end" => save_session_end(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "recover" => save_session_recover(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "list" => save_session_list(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        other => Err(usage_error(&format!(
            "unknown saves session subcommand `{other}`; expected begin, end, recover, or list"
        ))),
    };
}

/// One `save_session list` invocation.
pub(in crate::cli) fn save_session_list(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _save_set = options.save_set;
    let _revision = options.revision;
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let _backend = options.backend;

            let sessions = list_sessions(&game_root);
            if json
            {
                print_json_report(&sessions)?;
                return Ok(());
            }
            if sessions.is_empty()
            {
                println!("(no save sessions)");
            }
            for session in sessions
            {
                println!(
                    "{} {} set={} revision={} state={}{}{}",
                    session.session_id,
                    session.backend,
                    session.save_set,
                    session.revision,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!(" exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            " +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}
