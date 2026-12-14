
fn environment_build_command(
    context: EnvironmentCommandContext<'_>,
    modes: EnvironmentBuildModes,
) -> Result<(), AppError>
{
    let selected = u8::from(modes.copy_mode) + u8::from(modes.clone_mode) + u8::from(modes.hardlink_mode);
    if selected > 1
    {
        return Err(usage_error(
            "--copy, --clone and --hardlink are mutually exclusive",
        ));
    }
    // Default and --clone are isolated: block-clone large assets where
    // supported, copy the rest. --copy forces a pure copy; --hardlink opts
    // into shared storage (not a write barrier).
    let options = CowBuildOptions {
        hardlink: modes.hardlink_mode,
        hash_links: modes.hash_links,
        clone: !modes.copy_mode && !modes.hardlink_mode,
        force: modes.force,
    };
    let report = if context.subcommand == "rebuild"
    {
        rebuild_environment_with_options(context.game_root, context.profile, options)?
    }
    else
    {
        build_environment_with_options(context.game_root, context.profile, options)?
    };
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("profile: {}", report.profile);
    println!(
        "base files: {} ({} linked, {} copied)",
        report.stats.base.files, report.stats.base.linked, report.stats.base.copied
    );
    println!("write isolation: {}", report.stats.base.linked == 0);
    println!("overlay files: {}", report.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(report.stats.copied_bytes));
    println!("recipe: {}", report.recipe_sha256);
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    println!("manifest: {}", report.manifest_path);
    return Ok(());
}

fn environment_status_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let status = environment_status(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("environment: {}", status.environment_root);
    println!("built: {}", status.built);
    println!("stale: {}", status.stale);
    println!("game version changed: {}", status.game_version_changed);
    let Some(manifest) = &status.manifest
    else
    {
        return Ok(());
    };
    println!(
        "base files: {} ({} linked, {} copied)",
        manifest.stats.base.files, manifest.stats.base.linked, manifest.stats.base.copied
    );
    println!("overlay files: {}", manifest.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(manifest.stats.copied_bytes));
    if !manifest.recipe_sha256.is_empty()
    {
        println!("recipe: {}", manifest.recipe_sha256);
    }
    return Ok(());
}

fn environment_verify_command(
    context: EnvironmentCommandContext<'_>,
    expect_recipe: Option<String>,
) -> Result<(), AppError>
{
    let report = verify_environment(context.game_root, context.profile)?;
    if let Some(expected) = expect_recipe.as_deref()
    {
        let normalized = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if report.recipe_sha256.is_empty()
        {
            return Err(usage_error(
                "the environment manifest has no recipe digest; rebuild it first",
            ));
        }
        if normalized(expected) != normalized(&report.recipe_sha256)
        {
            return Err(AppError::Tool(format!(
                "environment recipe mismatch: expected {expected}, found {}",
                report.recipe_sha256
            )));
        }
    }
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("ok: {}", report.ok);
    if !report.recipe_sha256.is_empty()
    {
        println!("recipe: {}", report.recipe_sha256);
    }
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    for path in &report.missing
    {
        println!("missing: {path}");
    }
    for path in &report.changed
    {
        println!("changed: {path}");
    }
    for path in &report.unexpected
    {
        println!("unexpected: {path}");
    }
    for path in &report.unsafe_unexpected
    {
        println!("unsafe unexpected: {path}");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn environment_refresh_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let refreshed = refresh_environment_modloader(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&refreshed)?;
        return Ok(());
    }
    println!("environment {}: refreshed ModLoader profile", context.profile);
    println!("{} ({})", refreshed.entry.path, human_bytes(refreshed.entry.bytes));
    match &refreshed.rebuild_reason
    {
        Some(reason) => println!("rebuild needed: {reason}"),
        None => println!("the environment matches the profile"),
    }
    return Ok(());
}

/// The save-set side of an environment launch, kept together.
struct EnvironmentLaunchSaveSet<'a>
{
    explicit: Option<String>,
    new: Option<String>,
    revision: Option<String>,
    roots: &'a [PathBuf],
}

/// The launch flags `environment launch` parsed.
struct EnvironmentLaunchOptions<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    json: bool,
    shared: bool,
    wait: bool,
    save: EnvironmentLaunchSaveSet<'a>,
    from_live: bool,
    from_empty: bool,
    from_set: Option<String>,

    accept_live: bool,
    allow_cloud: bool,
}

/// The save-set decision a launch made before starting.
struct LaunchSaveSet
{
    selected: Option<String>,
    created_vault: Option<String>,
    unmanaged_note: Option<String>,
}

fn launch_environment_command(options: EnvironmentLaunchOptions<'_>) -> Result<(), AppError>
{
    validate_environment_launch_flags(&options)?;
    let profile_path = state_directory(options.game_root)
        .join("profiles")
        .join(format!("{}.json", options.profile));
    let profile_json = read_profile_json(&profile_path)?;
    let bound = profile_save_set(&profile_json);
    validate_managed_launch_requirement(&options, bound.as_deref())?;
    let resolved = resolve_launch_save_set(&options, bound)?;
    if let Some(set) = resolved.selected
    {
        return run_managed_environment_launch(&options, &set, resolved.created_vault.as_deref());
    }
    if let Some(note) = resolved.unmanaged_note
        && !options.json
    {
        println!("note: {note}");
    }
    let report = launch_environment(
        options.game_root,
        options.profile,
        if options.wait
        {
            LaunchWait::Wait
        }
        else
        {
            LaunchWait::Detach
        },
    )?;
    return print_unmanaged_launch(&options, &report);
}

fn validate_environment_launch_flags(
    options: &EnvironmentLaunchOptions<'_>,
) -> Result<(), AppError>
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.shared && (options.save.explicit.is_some() || options.save.new.is_some())
    {
        return Err(usage_error(
            "--shared cannot be combined with --save-set or --new-save-set",
        ));
    }
    if options.save.explicit.is_some() && options.save.new.is_some()
    {
        return Err(usage_error(
            "--save-set and --new-save-set are mutually exclusive",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if (options.from_live || options.from_empty || options.from_set.is_some())
        && options.save.new.is_none()
    {
        return Err(usage_error(
            "--from-live, --from-empty and --from-set require --new-save-set",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.from_live && (options.from_empty || options.from_set.is_some())
    {
        return Err(usage_error(
            "--from-live cannot be combined with --from-empty or --from-set",
        ));
    }
    if options.from_empty && options.from_set.is_some()
    {
        return Err(usage_error(
            "--from-empty and --from-set are mutually exclusive",
        ));
    }
    if options.save.revision.is_some() && options.from_set.is_none()
    {
        return Err(usage_error("--revision requires --from-set"));
    }
    return Ok(());
}

fn validate_managed_launch_requirement(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<&str>,
) -> Result<(), AppError>
{
    if options.shared || options.wait
    {
        return Ok(());
    }
    let default_vault = options.save.new.is_none()
        && options.save.explicit.is_none()
        && bound.is_none();
    let roots_resolve = default_vault
        && save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
            .is_ok();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.save.new.is_some()
        || options.save.explicit.is_some()
        || bound.is_some()
        || roots_resolve
    {
        return Err(usage_error(
            "managed save sessions need to observe the game exit; re-run without \
             --no-wait, or pass --shared for an unmanaged launch",
        ));
    }
    return Ok(());
}

fn resolve_launch_save_set(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<String>,
) -> Result<LaunchSaveSet, AppError>
{
    let mut created_vault = None;
    let mut unmanaged_note = None;
    let selected = if options.shared
    {
        None
    }
    else if let Some(name) = options.save.new.as_deref()
    {
        create_launch_save_vault(options, name)?;
        set_profile_save_set(options.game_root, options.profile, Some(name))?;
        Some(name.to_string())
    }
    else if let Some(name) = options.save.explicit.as_deref()
    {
        if !is_save_set_present(options.game_root, name)
        {
            return Err(usage_error(&format!(
                "save set `{name}` does not exist; create it with `saves set create` or pass --new-save-set"
            )));
        }
        Some(name.to_string())
    }
    else if let Some(bound) = bound
    {
        Some(bound)
    }
    else if let Ok((roots, _adapter, _profile_name)) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
    {
        let sources = save_root_sources(&roots);
        let (name, created) = ensure_environment_vault(options.game_root, options.profile, &sources)?;
        if created
        {
            created_vault = Some(name.clone());
        }
        Some(name)
    }
    else
    {
        unmanaged_note = Some(
            "no save root resolved, so this launch runs without a managed save session".to_string(),
        );
        None
    };
    return Ok(LaunchSaveSet {
        selected,
        created_vault,
        unmanaged_note,
    });
}

fn create_launch_save_vault(
    options: &EnvironmentLaunchOptions<'_>,
    name: &str,
) -> Result<(), AppError>
{
    if let Some(set) = options.from_set.as_deref()
    {
        create_save_set(
            options.game_root,
            name,
            None,
            NewSaveSetSource::FromSet {
                set,
                revision: options.save.revision.clone(),
            },
        )?;
        return Ok(());
    }
    let (roots, _adapter, _profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    let source = if options.from_empty
    {
        NewSaveSetSource::Empty(&sources)
    }
    else
    {
        NewSaveSetSource::Live(&sources)
    };
    create_save_set(options.game_root, name, None, source)?;
    return Ok(());
}
