//! Choosing the `-modprof` launch argument that activates a run's managed `ModLoader` profile.

use super::super::super::content::modloader_managed_profile_name;
use super::Path;

/// Append `-modprof <managed>` for a launch after a run, so ModLoader applies
/// the profile's managed section (priorities, IgnoreMods, IgnoreFiles) the run
/// wrote, unless the user's own arguments already choose a ModLoader mode
/// (`-nomods`, `-mod`, `-modprof` are mutually exclusive) or no managed section
/// was written. Every launch that follows a copy run goes through this.
pub(crate) fn add_modloader_profile_argument(
    game_root: &Path,
    profile_name: &str,
    launch_args: &mut Vec<String>,
)
{
    if should_launch_args_select_modloader_mode(launch_args)
    {
        return;
    }
    if let Some(managed) = modloader_run_profile(game_root, profile_name)
    {
        launch_args.push("-modprof".to_string());
        launch_args.push(managed);
    }
}

/// The `-modprof` profile name to activate for this run, or `None` when no
/// managed profile is present to activate. Decided by the just-written
/// `modloader.ini` itself — the presence of our `[Profiles.<name>.Priority]`
/// section is exactly the condition for activating it — so the launch argument
/// can never disagree with what was written, and an unreadable/absent ini simply
/// means "don't pass -modprof" (a no-op for the game either way).
/// Whether the user's launch args already pick a ModLoader mode (`-nomods`,
/// `-mod`, or `-modprof`). ModLoader treats these as mutually exclusive, so the
/// manager must not append its own `-modprof` on top — it would be ignored, and
/// silently overriding an explicit `-nomods` would be worse. Matched
/// case-insensitively, like ModLoader's own `_wcsicmp` parsing.
pub(in crate::planning::run) fn should_launch_args_select_modloader_mode(args: &[String]) -> bool
{
    return args.iter().any(|arg| {
        let arg = arg.trim();
        arg.eq_ignore_ascii_case("-nomods")
            || arg.eq_ignore_ascii_case("-mod")
            || arg.eq_ignore_ascii_case("-modprof")
    });
}

pub(in crate::planning::run) fn modloader_run_profile(game_root: &Path, profile_name: &str) -> Option<String>
{
    let managed = modloader_managed_profile_name(profile_name);
    // Any managed content section counts: a profile whose ModLoader mods are
    // all disabled has an IgnoreMods section and no Priority section. The run
    // wrote it in the ini's own code page, so it is read back in that page.
    let has_section = crate::planning::read_modloader_ini(game_root)
        .map(|text| {
            ["Priority", "IgnoreMods", "IgnoreFiles"].iter().any(|section| {
                let header = format!("[Profiles.{managed}.{section}]");
                text.lines().any(|line| line.trim().eq_ignore_ascii_case(&header))
            })
        })
        .unwrap_or(false);
    return has_section.then_some(managed);
}
