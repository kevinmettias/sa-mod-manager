
fn handle_config_init_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut force = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--force" => force = true,
            other => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let path = write_example_config(force)?;
    println!("wrote example config: {}", path.display());
    println!(
        "edit it to set game root, mod roots, 7-Zip path, detection rules, readme thresholds, watch interval, modloader prefix, infrastructure checks, launch defaults, log level, and default profile"
    );
    return Ok(());
}

fn handle_profiles_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return list_profiles(&game_root);
}

fn handle_profile_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor)?;
    return create_profile(&game_root, &safe_profile_name_warned(&name));
}

fn optional_game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    return optional_game_root_from_raw_arguments(remaining_arguments);
}

/// Normalize a name and warn (to stderr/log) if it had to be rewritten, so a CLI
/// user is told when e.g. `My Profile!` becomes `my_profile`.
fn safe_profile_name_warned(input: &str) -> String
{
    let result = safe_profile_name(input);
    let safe = result.name;
    let note = result.note;
    if let Some(note) = note
    {
        log_warn!("{note}");
    }
    return safe;
}

fn handle_profile_all_off_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Disabled);
}
fn handle_profile_all_on_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Enabled);
}

fn handle_game_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Only the `version` subcommand is consumed here: any other first
    // argument is the game folder (`game <game-root>`) and must reach the
    // game-root parser, not be dropped while it is checked.
    if arguments.first().map(String::as_str) == Some("version")
    {
        return handle_game_version_command(arguments.into_iter().skip(1).collect());
    }
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return inspect_game(&game_root);
}

fn handle_logs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    let log_path = state_directory(&game_root)
        .join("logs")
        .join("sa-mod-manager.log");
    println!("log: {}", log_path.display());
    match fs::read_to_string(&log_path)
    {
        Ok(text) => print_log_tail(&text),
        Err(_) => println!("(no diagnostics logged yet for this game folder)"),
    }
    return Ok(());
}

fn print_log_tail(text: &str)
{
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(LOG_TAIL_LINES);
    if start > 0
    {
        println!("... ({} earlier lines)", start);
    }
    for line in &lines[start..]
    {
        println!("{line}");
    }
}

pub(crate) fn usage_error(message: &str) -> AppError
{
    let owned_message = message.to_owned();
    return AppError::Usage(owned_message);
}

fn set_profile_activation_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return set_profile_mod_activation(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id }, activation);
}

fn print_usage()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
    println!();
    print_command_usage();
    print_plan_option_usage();
    print_global_option_usage();
    print_default_usage();
}

fn print_global_option_usage()
{
    println!("Global options (any position):");
    println!("  -v, --verbose                    More diagnostics (repeat/-vv for trace)");
    println!("  -q, --quiet                      Fewer diagnostics (-qq for errors only)");
    println!("  -h, --help                       Show this help");
    println!("  -V, --version                    Print the version and exit");
    println!(
        "  --config <path>                  Use this config file (overrides SA_MOD_MANAGER_CONFIG)"
    );
    println!(
        "  --7z <path>                      Use this 7-Zip executable (overrides SA_MOD_MANAGER_7Z)"
    );
    println!(
        "  --mod-roots <a;b>                Scan roots (overrides SA_MOD_MANAGER_MOD_ROOTS); path-separated"
    );
    println!(
        "  --install <id|path>              Operate on a registered game instance, or a direct install path"
    );
    println!(
        "  --variant <id>                   Launch variant inside the install (e.g. iv-ce, eflc)"
    );
    println!(
        "  --launcher <exe|path>            Preferred launcher under the install root (e.g. PlayGTAIV.exe)"
    );
    println!(
        "  --password-file <path>           Read an archive password from a file (preferred)"
    );
    println!(
        "  --password-env <VAR>             Read an archive password from an environment variable"
    );
    println!(
        "  --password <value>               Archive password (visible in the process list; prefer the file/env forms)"
    );
    println!("  Diagnostics also append to <game-root>/.sa-mod-manager/logs/sa-mod-manager.log");
    println!();
}

fn print_version()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
}

fn rollback_from_arguments(arguments: Vec<String>, label: &str) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required(label)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    // Like `cleanup-run`: a live run or a prepare owns the game folder until
    // it releases the run lock.
    let _run_lock = acquire_run_lock(&game_root)?;
    return rollback_journal(&journal_path, &game_root);
}

fn handle_foreign_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("foreign needs a subcommand: scan, state or diff"))?;
    let mut json = false;
    let mut apply = false;
    let mut path: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("foreign takes one path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let Some(path) = path else {
        return Err(usage_error(
            "foreign scan needs a folder of archives; state/diff need an installed.ini",
        ));
    };
    return match subcommand.as_str()
    {
        "scan" => foreign_scan_report(&path, OutputMode::from_json(json)),
        "state" => foreign_state_report(&path, OutputMode::from_json(json)),
        "diff" =>
        {
            let diff = diff_foreign_state(
                &path,
                game_root.as_deref(),
                profile.as_deref(),
            )?;
            foreign_diff_report(&diff, OutputMode::from_json(json))
        }
        "apply" =>
        {
            let request = ForeignApplyRequest {
                path: path.clone(),
                game_root,
                profile,
                apply,
                json,
            };
            foreign_apply_command(request)
        }
        other => Err(AppError::Usage(format!(
            "unknown foreign subcommand `{other}`; expected scan, state, diff or apply"
        ))),
    };
}

fn foreign_apply_command(request: ForeignApplyRequest) -> Result<(), AppError>
{
    let game_root = request
        .game_root
        .unwrap_or_else(default_game_root_path);
    let profile = request
        .profile
        .unwrap_or_else(|| read_active_profile(&game_root));
    let report = activate_profile_from_foreign(
        &game_root,
        &profile,
        &request.path,
        if request.apply
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    return foreign_apply_report(&report, OutputMode::from_json(request.json));
}

struct CliArguments
{
    values: VecDeque<String>,
}

impl CliArguments
{
    fn new(values: Vec<String>) -> Self
    {
        let values = VecDeque::from(values);
        return Self { values };
    }

    fn required(&mut self, label: &str) -> Result<String, AppError>
    {
        return match self.values.pop_front()
        {
            Some(value) => Ok(value),
            None => {
                let message = format!("missing {label}");
                Err(AppError::Usage(message))
            }
        };
    }

    fn next_optional(&mut self) -> Option<String>
    {
        return self.values.pop_front();
    }

    fn remaining(self) -> Vec<String>
    {
        return self.values.into_iter().collect();
    }
}

fn foreign_apply_report(
    report: &ForeignActivationReport,
    json: OutputMode,
) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize foreign apply: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let suffix = if report.applied
    {
        "; activation written"
    }
    else if report.activated > 0
    {
        " (preview; pass --apply to enable)"
    }
    else
    {
        ""
    };
    println!(
        "profile {}: {} foreign mod(s), {} matched, {} activated, {} already enabled{}",
        report.profile,
        report.foreign_mods,
        report.matched.len(),
        report.activated,
        report.already_enabled,
        suffix
    );
    for name in &report.unmatched
    {
        println!("  unmatched: {name}");
    }
    return Ok(());
}

fn set_all_profile_mods_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_all_profile_mods(&game_root, &safe_name(&profile), activation);
}

fn game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_game_root_from_arguments(remaining_arguments, fallback_game_root);
}

/// The game folder a command takes with or without `--game`. A `--game` value
/// was already resolved and checked on the way in; a folder given bare is
/// resolved and checked here the same way.
fn optional_game_root_from_raw_arguments(arguments: Vec<String>) -> Result<PathBuf, AppError>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG => Ok(cursor
            .next_optional()
            .map(PathBuf::from)
            .unwrap_or_else(default_game_root_path)),
        Some(path) => existing_game_root(&path),
        None => Ok(default_game_root_path()),
    };
}

struct ForeignApplyRequest
{
    path: PathBuf,
    game_root: Option<PathBuf>,
    profile: Option<String>,
    apply: bool,
    json: bool,
}

fn default_game_root_path() -> PathBuf
{
    return crate::settings::default_game_root();
}

fn parse_game_root_from_arguments(
    args: Vec<String>,
    fallback: PathBuf,
) -> Result<PathBuf, AppError>
{
    let mut game_root = fallback;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next()
    {
        match arg.as_str()
        {
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other => {
                let message = format!("unexpected argument `{other}`");
                return Err(AppError::Usage(message));
            }
        }
    }
    return Ok(game_root);
}

#[cfg(test)]
mod rollback_command_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn rollback_waits_for_a_live_run()
    {
        // A managed launch holds the run lock while the game runs, and
        // `cleanup-run` takes it. `rollback` restored a journal's files
        // without it, under the running game or between a prepare's backups
        // and its copies.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-rollback-locked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create fixture");
        let added = root.join("added.txt");
        fs::write(&added, "installed").fixture("write fixture");
        let journal = journals.join("install-locked.journal");
        fs::write(&journal, format!("version=1\nnew={}\n", escape_value(&added.display().to_string())))
            .fixture("write journal");
        let arguments = vec![
            journal.display().to_string(),
            GAME_FLAG.to_string(),
            root.display().to_string(),
        ];

        let live_run = acquire_run_lock(&root).fixture("a run is live");
        let refused = handle_rollback_command(arguments.clone());
        assert!(refused.is_err(), "rollback waits for the live run");
        assert!(added.exists(), "the game folder is untouched");
        drop(live_run);

        handle_rollback_command(arguments).fixture("rollback once the run ends");
        assert!(!added.exists(), "the journal's file is taken back");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
