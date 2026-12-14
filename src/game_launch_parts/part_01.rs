use crate::prelude::*;

/// Launch with an explicit launcher preference (profile > CLI > config is
/// resolved by the caller). The launcher may be an absolute path or a name under
/// the install/game root, e.g. `PlayGTAIV.exe`.
/// One game launch: the install root, the variant and launcher to use, and the
/// arguments and environment to pass.
pub(crate) struct GameLaunch<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) variant: Option<&'a str>,
    pub(crate) launcher: Option<&'a str>,
    pub(crate) args: &'a [String],
    pub(crate) env: &'a BTreeMap<String, String>,
}

pub(crate) fn launch_game_executable_with_launcher(
    request: GameLaunch<'_>,
) -> Result<std::process::Child, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        args,
        env,
    } = request;
    let executable = game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    })?;
    let child = Command::new(&executable)
        .current_dir(game_root)
        .args(args)
        .envs(env)
        .spawn()?;
    return Ok(child);
}

/// Launch a user-configured external tool (MO2's "executables"): spawn it from
/// its own directory so relative resources resolve, and detach — unlike the
/// game, tools are not materialized, watched, or cleaned up.
pub(crate) fn launch_external_tool_from_arguments(
    path: &Path,
    args: &[String],
) -> Result<std::process::Child, AppError>
{
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "tool executable not found: {}",
            path.display()
        )));
    }
    let working_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let child = Command::new(path)
        .current_dir(working_dir)
        .args(args)
        .spawn()?;
    return Ok(child);
}

/// Guard destructive/state-creating operations against a wrong `game_root`.
///
/// Refuses to scaffold manager state or copy files into a directory that does
/// not look like a GTA San Andreas install (no `gta_sa.exe`/`gta-sa.exe`), so a
/// mistyped `--game <path>` or UI game-folder field cannot write into an
/// unrelated directory.
pub(crate) fn ensure_gta_install(game_root: &Path) -> Result<(), AppError>
{
    if crate::game::discover_install_at(game_root).is_some()
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "`{}` does not look like a supported game install (no GTA SA, GTA IV/EFLC, GTA V or Saints Row executable); point --game or the game folder at the real install",
        game_root.display()
    )));
}

pub(crate) fn game_executable_path(game_root: &Path) -> Option<PathBuf>
{
    return game_executable_path_for_variant(game_root, crate::settings::selected_variant())
        .ok()
        .flatten();
}

/// Resolve the executable to launch, honoring an explicit launcher preference.
/// A launcher name is searched under the install root first, then the selected
/// game root; an absolute path must exist as given.
pub(crate) fn game_executable_path_for_launch(
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    if let Some(launcher) = launcher.map(str::trim).filter(|value| !value.is_empty())
    {
        let as_path = Path::new(launcher);
        if as_path.is_absolute()
        {
            if as_path.is_file()
            {
                return Ok(Some(as_path.to_path_buf()));
            }
            return Err(AppError::Usage(format!(
                "configured launcher does not exist: {}",
                as_path.display()
            )));
        }
        let mut roots = vec![game_root.to_path_buf()];
        if let Some(install) = crate::game::discover_install_at(game_root)
        {
            let install_root = PathBuf::from(&install.root);
            if install_root != game_root
            {
                roots.insert(0, install_root);
            }
        }
        for root in roots
        {
            let candidate = root.join(launcher);
            if candidate.is_file()
            {
                return Ok(Some(candidate));
            }
        }
        return Err(AppError::Usage(format!(
            "configured launcher `{launcher}` was not found under {}",
            game_root.display()
        )));
    }
    return game_executable_path_for_variant(game_root, variant);
}

/// Resolve the executable for a specific variant. When `variant` is given but
/// the install does not expose it, this is an error naming the available ids
/// rather than a silent fallback to a different executable.
pub(crate) fn game_executable_path_for_variant(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    return game_executable_path_for_variant_impl(game_root, variant);
}

fn game_executable_path_for_variant_impl(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    if let Some(install) = crate::game::discover_install_at(game_root)
    {
        let install_root = PathBuf::from(&install.root);
        let selected: Vec<&GameVariant> = match variant
        {
            Some(id) => {
                let matched: Vec<&GameVariant> = install
                    .variants
                    .iter()
                    .filter(|candidate| candidate.id == id)
                    .collect();
                if matched.is_empty()
                {
                    let available: Vec<&str> = install
                        .variants
                        .iter()
                        .map(|candidate| candidate.id.as_str())
                        .collect();
                    return Err(AppError::Usage(format!(
                        "variant `{id}` is not available for {} (known: {})",
                        install.display_name,
                        available.join(", ")
                    )));
                }
                matched
            }
            None => install.variants.iter().collect(),
        };
        if let Some(path) = first_existing_executable(&install_root, &selected)
        {
            return Ok(Some(path));
        }
        if variant.is_some()
        {
            return Err(AppError::Usage(format!(
                "variant `{}` has no executable under {}",
                variant.unwrap_or_default(),
                install_root.display()
            )));
        }
    }
    return Ok(first_executable_named(
        game_root,
        &["gta_sa.exe".to_string(), "gta-sa.exe".to_string()],
    ));
}

/// The first executable one of the candidate variants names under `root`.
fn first_existing_executable(
    root: &Path,
    candidates: &[&GameVariant],
) -> Option<PathBuf>
{
    for candidate in candidates
    {
        if let Some(path) = first_executable_named(root, &candidate.executables)
        {
            return Some(path);
        }
    }
    return None;
}

/// Whether `pid` names a live program and, when the creation fingerprint taken
/// with the id was recorded, still that program. Windows gives a closed
/// program's id to programs it starts later, so an id alone can name an
/// unrelated program; every record that keeps a process id (the install and
/// run locks, a pending run) is judged here. It tells an install or run that
/// is genuinely still running from one whose process died part way. Off
/// Windows no fingerprint can be taken and it conservatively reports `false`.
pub(crate) fn is_program_running_as(pid: u32, start_ticks: Option<u64>) -> bool
{
    let Some(current) = program_start_ticks(pid) else {
        return false;
    };
    return start_ticks.is_none_or(|expected| expected == current);
}

/// A Windows creation-time fingerprint for `pid`, used to tell a live process
/// apart from a *different* process that later reused the same PID.
///
/// Returns `None` when the process cannot be opened (gone, or not ours to
/// query) and always `None` off Windows. This replaces spawning `tasklist`:
/// `OpenProcess` is cheaper, needs no output parsing, and cannot be fooled by a
/// PID's digits appearing in another column of a text table.
pub(crate) fn program_start_ticks(pid: u32) -> Option<u64>
{
    if pid == 0
    {
        return None;
    }
    #[cfg(windows)]
    {
        winproc::program_start_ticks(pid)
    }
    #[cfg(not(windows))]
    return {
        None;
    };
}

/// Creation-time fingerprint of the current process, recorded in the install
/// lock so a later PID reuse can be detected on recovery. `None` off Windows.
pub(crate) fn current_program_start_ticks() -> Option<u64>
{
    #[cfg(windows)]
    {
        winproc::current_program_start_ticks()
    }
    #[cfg(not(windows))]
    return {
        None;
    };
}

/// How long a launch that ended quickly is given for the game it handed off to
/// to appear: Steam restarts a game started outside it, and the Rockstar
/// launcher signs in before it starts the game.
#[cfg(not(test))]
const HANDOFF_GRACE: Duration = Duration::from_secs(45);
#[cfg(test)]
const HANDOFF_GRACE: Duration = Duration::from_secs(3);
/// A launched process that ends sooner than this may have handed the game off;
/// one that ran longer was the game session itself.
#[cfg(not(test))]
const QUICK_EXIT: Duration = Duration::from_secs(90);
#[cfg(test)]
const QUICK_EXIT: Duration = Duration::from_secs(2);
const HANDOFF_POLL: Duration = Duration::from_millis(500);

/// Return once no game program of this install runs. The process a launch
/// started is not always the game: a launcher (`PlayGTAIV.exe`,
/// `PlayGTAV.exe`) starts it and exits, and a game started outside Steam or
/// the Rockstar launcher has them restart it and exits. A run must not be
/// rolled back until the game it handed off to has closed too.
pub(crate) fn wait_for_handed_off_game(game_root: &Path, launched_for: Duration)
{
    let waiting = Instant::now();
    let mut seen = false;
    // unbounded-loop: allow: it waits for a game session the user ends; with no game running it stops after the grace period
    loop
    {
        let running = running_install_programs(game_root);
        if running.is_empty()
        {
            // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
            if seen || launched_for >= QUICK_EXIT || waiting.elapsed() >= HANDOFF_GRACE
            {
                return;
            }
        }
        else if !seen
        {
            seen = true;
            log_info!(
                "the launched process exited but the game runs on (process {}); cleaning up once it closes",
                running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
            );
        }
        std::thread::sleep(HANDOFF_POLL);
    }
}

/// Process ids running one of this install's game executables (by name, then
/// confirmed by the image's full path, so a copy of the game elsewhere does not
/// count). Always empty off Windows.
pub(crate) fn running_install_programs(game_root: &Path) -> Vec<u32>
{
    #[cfg(windows)]
    {
        let names: Vec<String> = crate::constants::game_executable_names()
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let root = comparable_path(&game_root.canonicalize().unwrap_or_else(|_| game_root.to_path_buf()));
        return winproc::running_programs()
            .into_iter()
            .filter(|(name, _)| names.contains(&name.to_ascii_lowercase()))
            .filter_map(|(_, pid)| {
                let image = comparable_path(&winproc::program_image_path(pid)?);
                return image.starts_with(&format!("{root}\\")).then_some(pid);
            })
            .collect();
    }
    #[cfg(not(windows))]
    return {
        let _ = game_root;
        Vec::new()
    };
}

/// A path as text for prefix comparison: no verbatim prefix, backslashes,
/// lowercase, no trailing separator.
fn comparable_path(path: &Path) -> String
{
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix("\\\\?\\").unwrap_or(&text);
    return text.trim_end_matches('\\').to_ascii_lowercase();
}

/// How long a launch that ended quickly is given for the game it handed off to.
pub(crate) fn handoff_grace() -> Duration
{
    return HANDOFF_GRACE;
}

/// Whether a launched process that ran this long may have handed the game off
/// rather than been the game session itself.
pub(crate) fn is_ended_quickly(launched_for: Duration) -> bool
{
    return launched_for < QUICK_EXIT;
}

/// How long a launch must run to count as the game session itself.
#[cfg(test)]
pub(crate) fn quick_exit_window() -> Duration
{
    return QUICK_EXIT;
}

/// The first of `names` that exists under `root`.
fn first_executable_named(root: &Path, names: &[String]) -> Option<PathBuf>
{
    for name in names
    {
        let path = root.join(name);
        if path.exists()
        {
            return Some(path);
        }
    }
    return None;
}
