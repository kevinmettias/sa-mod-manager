
/// Restore a snapshot after the confirmation and lock, then report the result.
struct SaveRestoreCommandOptions<'a>
{
    game_root: &'a Path,
    policy: &'a ResolvedSavePolicy,
    positional: &'a [String],
    yes: bool,
    force: bool,
}

fn handle_saves_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Save sets and managed sessions have their own flag grammar; dispatch them
    // before the legacy save-policy parser so new flags are not rejected.
    if let Some(first) = arguments.first()
    {
        if first == "inspect"
        {
            return handle_save_inspect_command(arguments.into_iter().skip(1).collect());
        }
        if first == "dump"
        {
            return handle_save_dump_command(arguments.into_iter().skip(1).collect());
        }
        if first == "get"
        {
            return handle_save_get_command(arguments.into_iter().skip(1).collect());
        }
        if first == "patch"
        {
            return handle_save_patch_command(arguments.into_iter().skip(1).collect());
        }
        if first == "diff"
        {
            return handle_save_diff_command(arguments.into_iter().skip(1).collect());
        }
        if first == "copy"
        {
            return handle_save_copy_command(arguments.into_iter().skip(1).collect());
        }
        if first == "preset"
        {
            return handle_save_preset_command(arguments.into_iter().skip(1).collect());
        }
        if first == "edit"
        {
            return handle_save_edit_command(arguments.into_iter().skip(1).collect());
        }
        if first == "artifact"
        {
            return handle_save_artifact_command(arguments.into_iter().skip(1).collect());
        }
        if first == "runtime"
        {
            return handle_save_runtime_command(arguments.into_iter().skip(1).collect());
        }
        if first == "replay"
        {
            return handle_save_replay_command(arguments.into_iter().skip(1).collect());
        }
        if first == "set"
        {
            return handle_save_set_command(arguments.into_iter().skip(1).collect());
        }
        if first == "session"
        {
            return handle_save_session_command(arguments.into_iter().skip(1).collect());
        }
    }
    let mut subcommand = "history".to_string();
    let mut game_root = None;
    let mut profile = None;
    let mut overrides = SavePolicyOverrides::default();
    let mut positional = Vec::new();
    let mut force = false;
    let mut yes = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--save-backup" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup requires off|snapshot|prompt"));
                };
                overrides.mode = Some(SaveBackupMode::from_name(&value).ok_or_else(|| {
                    usage_error("--save-backup requires off|snapshot|prompt")
                })?);
            }
            "--save-backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup-dir requires a path"));
                };
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--save-retention" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-retention requires a count"));
                };
                overrides.retention = Some(value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("--save-retention requires a positive integer: {err}"))
                })?);
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    if let Some(first) = positional.first()
    {
        subcommand = first.clone();
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let policy = resolve_save_policy(&game_root, &profile, &overrides);
    return match subcommand.as_str()
    {
        "discover" => return print_saves_discovery(&policy),
        "snapshot" => {
            let snapshot = snapshot_saves(&game_root, &profile, &policy, "manual")?;
            match snapshot
            {
                Some(snapshot) => println!("snapshot: {}", snapshot.directory),
                None => println!("snapshot: none (disabled or no save files)"),
            }
            return Ok(());
        }
        "history" => return print_saves_history(&game_root),
        "record" => {
            let recorded = record_current_saves(&game_root, &profile, &policy)?;
            println!("recorded {recorded} save(s) for profile {profile}");
            return Ok(());
        }
        "restore" => restore_saves_command(SaveRestoreCommandOptions {
            game_root: &game_root,
            policy: &policy,
            positional: &positional,
            yes,
            force,
        }),

        "prune" => {
            prune_save_snapshots(&policy, &profile)?;
            println!("pruned profile {profile}: {}", policy.backup_dir.display());
            return Ok(());
        }
        "policy" => print_saves_policy(&profile, &policy),

        other => {
            return Err(AppError::Usage(format!(
                "unknown saves subcommand `{other}`; expected discover, snapshot, history, record, restore, prune, or policy"
            )));
        }
    };
}

fn restore_saves_command(options: SaveRestoreCommandOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let policy = options.policy;
    let positional = options.positional;
    let yes = options.yes;
    let force = options.force;
    let selector = positional.get(1).ok_or_else(|| {
        usage_error("saves restore needs a snapshot id or directory")
    })?;
    if !yes
    {
        return Err(usage_error(
            "saves restore overwrites live saves; re-run with --yes (and --force if newer)",
        ));
    }
    let _lock = acquire_run_lock(game_root)?;
    let result = restore_save_snapshot(game_root, policy, selector, ForceMode::from_force(force))?;
    println!("restored snapshot: {}", result.snapshot);
    println!("files restored   : {}", result.restored);
    if let Some(safety) = &result.safety_snapshot
    {
        println!("pre-restore copy : {safety}");
    }
    return Ok(());
}

/// Print the resolved save policy for the active profile.
fn print_saves_policy(profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    println!("profile: {profile}");
    println!("mode: {}", policy.mode.label());
    println!(
        "save root: {}",
        policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(not found)".to_string())
    );
    println!("backup dir: {}", policy.backup_dir.display());
    println!("retention: {}", policy.retention);
    return Ok(());
}

/// Resolve the live save roots for a profile or an explicit root. Save sets are
/// single-root for now, but the manifest format already carries a root list.
type ResolvedSaveRoots = (Vec<(String, PathBuf)>, Option<String>, String);

/// One `saves set providers` invocation.
fn save_set_providers(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let json = options.json;

            let providers = capture_provider_descriptors();
            if json
            {
                print_json_report(&providers)?;
                return Ok(());
            }
            for provider in providers
            {
                let mut capabilities = Vec::new();
                if provider.file_state
                {
                    capabilities.push("file state");
                }
                if provider.transient_state
                {
                    capabilities.push("transient state");
                }
                if provider.machine_state
                {
                    capabilities.push("machine state");
                }
                if provider.restore
                {
                    capabilities.push("restorable");
                }
                println!(
                    "{:<10} {} [{}] — {}",
                    provider.kind,
                    provider.display,
                    capabilities.join(", "),
                    provider.notes
                );
            }
            return Ok(());

}

/// One `saves set list` invocation.
fn save_set_list(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _description = options.description;
    let _revision = options.revision;
    let game_root = options.game_root;
    let json = options.json;

            let sets = list_save_sets(&game_root)?;
            if json
            {
                print_json_report(&sets)?;
                return Ok(());
            }
            if sets.is_empty()
            {
                println!("(no save sets)");
            }
            for set in sets
            {
                println!(
                    "{}: {} revision(s), active {}{}",
                    set.name,
                    set.revisions,
                    set.active.as_deref().unwrap_or("(none)"),
                    set.description
                        .as_deref()
                        .map(|description| format!(" — {description}"))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}

/// The parsed options one save-set subcommand runs on.
struct SaveSetCommandOptions
{
    profile: Option<String>,
    save_roots: Vec<PathBuf>,
    description: Option<String>,
    label_text: Option<String>,
    tags: Vec<String>,
    capture_provider: Option<String>,
    capture_format: Option<String>,
    artifact_path: Option<PathBuf>,
    from_set: Option<String>,
    revision: Option<String>,
    positional: Vec<String>,
    game_root: PathBuf,
    json: bool,
    reason: String,
    from_live: bool,
    empty: bool,
    clear: bool,
    dry_run: bool,
}

/// One `saves set create` invocation.
fn save_set_create(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let description = options.description;
    let from_set = options.from_set;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let from_live = options.from_live;
    let empty = options.empty;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set create needs a name"))?;
            if positional.len() > 1
            {
                return Err(usage_error("saves set create takes one name"));
            }
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if from_live && (from_set.is_some() || empty)
            {
                return Err(usage_error(
                    "--from-live cannot be combined with --from-set or --empty",
                ));
            }
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let source = if let Some(set) = from_set.as_deref()
            {
                NewSaveSetSource::FromSet {
                    set,
                    revision: options.revision.clone(),
                }
            }
            else if empty
            {
                NewSaveSetSource::Empty(&sources)
            }
            else
            {
                NewSaveSetSource::Live(&sources)
            };
            let created =
                create_save_set(&game_root, name, description.as_deref(), source)?;
            if json
            {
                print_json_report(&created)?;
                return Ok(());
            }
            println!(
                "created save set {} ({} revision(s))",
                created.name, created.revisions
            );
            return Ok(());

}

fn save_roots_for_command(
    game_root: &Path,
    profile: Option<&str>,
    save_roots: &[PathBuf],
) -> Result<ResolvedSaveRoots, AppError>
{
    let profile_name = profile
        .map(safe_name)
        .unwrap_or_else(|| read_active_profile(game_root));
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
    if !save_roots.is_empty()
    {
        // Roots are positional; labels are stable and only used for evidence.
        let roots = save_roots
            .iter()
            .enumerate()
            .map(|(index, path)| {
                (
                    if index == 0
                    {
                        "saves".to_string()
                    }
                    else
                    {
                        format!("saves-{}", index + 1)
                    },
                    path.clone(),
                )
            })
            .collect();
        return Ok((roots, adapter, profile_name));
    }
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
        .ok_or_else(|| {
            usage_error(
                "no save root resolved; pass --save-root or configure the save policy",
            )
        })?;
    return Ok((vec![("saves".to_string(), root)], adapter, profile_name));
}

fn save_root_sources(roots: &[(String, PathBuf)]) -> Vec<SaveRootSource<'_>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}
