//! The launch argument that starts the game with the loader profile a run wrote.

use super::super::super::content::LoaderRules;
use super::Path;

/// Add the loader's profile argument for a launch after a run, so that the
/// loader applies the order and ignore lists the run wrote. Every launch that
/// follows a copy run goes through this. Nothing is added for a loader that has
/// no such argument, when `launch_args` already choose what it loads, or when
/// no profile was written.
pub(crate) fn add_modloader_profile_argument(
    game_root: &Path,
    profile_name: &str,
    launch_args: &mut Vec<String>,
)
{
    let rules = LoaderRules::of_game(game_root);
    let Some(profiles) = rules.profiles() else
    {
        return;
    };
    let Some(argument) = profiles.launch_argument() else
    {
        return;
    };
    if profiles.is_chosen_by(launch_args)
    {
        return;
    }
    if let Some(managed) = modloader_run_profile(game_root, profile_name)
    {
        launch_args.push(argument.to_string());
        launch_args.push(managed);
    }
}

/// The loader profile of `profile_name` to start this run with, or `None` when
/// the loader's config holds none. The config just written decides it, so the
/// argument can never disagree with what was written. It is read back in the
/// code page the run wrote it in.
pub(in crate::planning::run) fn modloader_run_profile(game_root: &Path, profile_name: &str) -> Option<String>
{
    let rules = LoaderRules::of_game(game_root);
    let profiles = rules.profiles()?;
    let managed = profiles.managed_name(profile_name);
    let ini = crate::planning::read_modloader_ini(game_root)?;
    return profiles.has_rules(&ini, &managed).then_some(managed);
}
