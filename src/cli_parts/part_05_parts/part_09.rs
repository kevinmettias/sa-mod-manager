
fn handle_save_set_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves set needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut description: Option<String> = None;
    let mut reason = "manual capture".to_string();
    let mut label_text: Option<String> = None;
    let mut tags: Vec<String> = Vec::new();
    let mut capture_provider: Option<String> = None;
    let mut capture_format: Option<String> = None;
    let mut artifact_path: Option<PathBuf> = None;
    let mut from_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut from_live = false;
    let mut empty = false;
    let mut clear = false;
    let mut dry_run = false;
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--from-live" => from_live = true,
            "--empty" => empty = true,
            "--clear" => clear = true,
            "--dry-run" => dry_run = true,
            "--description" => {
                description = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--description needs text"))?,
                );
            }
            "--reason" => {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--label" => {
                label_text = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--label needs text"))?,
                );
            }
            "--tag" => {
                tags.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--tag needs text"))?,
                );
            }
            "--provider" => {
                capture_provider = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--provider needs a name"))?,
                );
            }
            "--format" => {
                capture_format = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--format needs a name"))?,
                );
            }
            "--artifact" => {
                artifact_path = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--artifact needs a path"))?,
                ));
            }
            "--from-set" => {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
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
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    // Only gc previews. Every other subcommand took the flag and ignored it,
    // so a "dry run" created, imported or captured for real.
    if dry_run && subcommand != "gc"
    {
        return Err(AppError::Usage(format!(
            "saves set {subcommand} has no --dry-run; only `saves set gc` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "providers" => save_set_providers(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "list" => save_set_list(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "create" => save_set_create(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "show" => {
            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set show needs a name"))?;
            return show_save_set(&game_root, name, OutputMode::from_json(json));
        }
        "link" => save_set_link(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unlink" => save_set_unlink(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "diff" => save_set_diff(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "import" => save_set_import(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "gc" => save_set_gc(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "label" => save_set_label(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "capture" => save_set_capture(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "branch" => save_set_branch(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "bind" => save_set_bind(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unbind" => {
            if clear || positional.len() == 1
            {
                let name = positional
                    .first()
                    .ok_or_else(|| usage_error("saves set unbind needs a profile"))?;
                set_profile_save_set(&game_root, &safe_name(name), None)?;
                println!("{name} no longer binds a save set");
                return Ok(());
            }
            Err(usage_error("saves set unbind takes one profile"))
        }
        other => Err(usage_error(&format!(
            "unknown saves set subcommand `{other}`; expected list, create, show, capture, import, branch, label, bind, unbind, or gc"
        ))),
    };
}

/// Print one save set's revisions, as JSON or as the human report.
fn show_save_set(game_root: &std::path::Path, name: &str, json: OutputMode) -> Result<(), AppError>
{
    let index = read_save_set_index(game_root, name)?;
    if json.is_json()
    {
        print_json_report(&index)?;
        return Ok(());
    }
    println!("save set: {}", index.name);
    println!("active: {}", index.active.as_deref().unwrap_or("(none)"));
    for revision in &index.revisions
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .filter(|provider| *provider != "save-file")
            .map(|provider| {
                format!(
                    " via {provider}{}",
                    revision
                        .capture_format
                        .as_deref()
                        .map(|format| format!(" ({format})"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_default();
        println!(
            "  {} {} [{}] {} file(s) {}{}{}{}{}",
            revision.id,
            revision.reason,
            revision.source,
            revision.file_count,
            human_bytes(revision.total_bytes),
            revision
                .label
                .as_deref()
                .map(|label| format!(" — {label}"))
                .unwrap_or_default(),
            if revision.tags.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" [{}]", revision.tags.join(", "))
            },
            provider,
            revision
                .parent
                .as_deref()
                .map(|parent| format!(" parent {parent}"))
                .unwrap_or_default()
        );
        if !revision.linked_artifacts.is_empty()
        {
            println!(
                "    artifacts: {}",
                revision
                    .linked_artifacts
                    .iter()
                    .map(|artifact| format!("{} ({})", artifact.provider, artifact.sha256))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if let Some(metadata) = &revision.save_metadata
        {
            println!(
                "    save: {}{}{}{}",
                metadata
                    .name
                    .as_deref()
                    .map(|name| format!("{name}, "))
                    .unwrap_or_default(),
                metadata
                    .money
                    .map(|money| format!("${money}, "))
                    .unwrap_or_default(),
                metadata
                    .missions
                    .map(|missions| format!("{missions} mission(s)"))
                    .unwrap_or_default(),
                if metadata.checksum_ok {
                    ""
                } else {
                    " (checksum mismatch)"
                }
            );
        }
    }
    return Ok(());
}

/// The parsed options one save-session subcommand runs on.
struct SaveSessionCommandOptions
{
    save_set: Option<String>,
    revision: Option<String>,
    profile: Option<String>,
    session_id: Option<String>,
    save_roots: Vec<PathBuf>,
    game_root: PathBuf,
    json: bool,
    backend: String,
    accept_live: bool,
    allow_cloud: bool,
    keep_live: bool,
}

/// One `save_session begin` invocation.
fn save_session_begin(options: SaveSessionCommandOptions) -> Result<(), AppError>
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
fn save_session_end(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let keep_live = options.keep_live;

            let ended = end_save_session(
                &game_root,
                session_id.as_deref(),
                if keep_live
                {
                    LiveSaves::Keep
                }
                else
                {
                    LiveSaves::Restore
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
fn save_session_recover(options: SaveSessionCommandOptions) -> Result<(), AppError>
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
