//! A profile's launch variant, launcher executable, arguments and environment.

use super::{Path, AppError, profile_json_path, read_profile_json, load_profile_for_edit, write_profile_json, BTreeMap};

/// The launch variant a profile declares, if its file names one.
pub(crate) fn profile_variant(game_root: &Path, profile_name: &str) -> Result<Option<String>, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Ok(None);
    }
    return Ok(read_profile_json(&profile_path)?.variant);
}

/// The variant a launch of `profile_name` uses: an explicit choice (the
/// command line's `--variant`) wins, then the profile's own; `None` leaves the
/// install's first variant. Every launch path (native, VFS, a managed save
/// session's launcher check) resolves through this so they start the same
/// executable.
pub(crate) fn launch_variant(
    game_root: &Path,
    profile_name: &str,
    explicit: Option<&str>,
) -> Result<Option<String>, AppError>
{
    if let Some(variant) = explicit
    {
        return Ok(Some(variant.to_string()));
    }
    return profile_variant(game_root, profile_name);
}

/// Bind a profile to a launch variant (for example `eflc`); an empty value
/// clears it so the install default applies again.
pub(crate) fn set_profile_variant(
    game_root: &Path,
    profile_name: &str,
    variant: Option<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.variant = variant.filter(|value| !value.trim().is_empty());
    return write_profile_json(game_root, &profile);
}

/// Set (or clear) a profile's preferred launcher executable.
pub(crate) fn set_profile_launch_executable(
    game_root: &Path,
    profile_name: &str,
    launcher: Option<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.launch_executable = launcher.filter(|value| !value.trim().is_empty());
    return write_profile_json(game_root, &profile);
}

/// The launcher executable a profile declares, if its file names one.
pub(crate) fn profile_launch_executable(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<String>, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Ok(None);
    }
    return Ok(read_profile_json(&profile_path)?.launch_executable);
}

/// The launch arguments and environment for a profile, defaulting to empty when
/// the profile file is absent so the caller can surface its own missing-profile
/// error.
pub(crate) fn profile_launch_settings(
    game_root: &Path,
    profile_name: &str,
) -> Result<(Vec<String>, BTreeMap<String, String>), AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    let (profile_args, profile_env) = if profile_path.exists() {
        let profile = read_profile_json(&profile_path)?;
        (profile.launch_args, profile.launch_env)
    } else {
        (Vec::new(), BTreeMap::new())
    };
    return Ok((
        resolve_launch_args(profile_args, crate::settings::default_launch_args()),
        resolve_launch_environment(profile_env, crate::settings::default_launch_environment()),
    ));
}

/// A profile's own launch args take precedence; a profile that sets none falls
/// back to the config-level default so a global flag (e.g. `-nointro`) can apply
/// everywhere without editing each profile.
pub(super) fn resolve_launch_args(profile_args: Vec<String>, defaults: &[String]) -> Vec<String>
{
    return if profile_args.is_empty()
    {
        defaults.to_vec()
    }
    else
    {
        profile_args
    };
}

/// Merge the config default launch env under the profile's own env; a key set by
/// the profile overrides the same key from the default.
pub(super) fn resolve_launch_environment(
    profile_env: BTreeMap<String, String>,
    defaults: &BTreeMap<String, String>,
) -> BTreeMap<String, String>
{
    let mut merged = defaults.clone();
    merged.extend(profile_env);
    return merged;
}

pub(crate) fn set_profile_launch_args(
    game_root: &Path,
    profile_name: &str,
    args: Vec<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.launch_args = args;
    write_profile_json(game_root, &profile)?;
    println!(
        "set {} launch args for profile `{profile_name}`",
        profile.launch_args.len()
    );
    return Ok(());
}
