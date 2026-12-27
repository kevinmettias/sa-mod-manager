//! Each enabled install root checked as a run will copy it: roots that leave their folder, forbidden or missing sources, plugins sent where the game's script runtime never loads them.

use super::{ModConfigJson, ProfileModEntry, Path, PreflightOutcome, AppError, effective_install_roots, path_from_package_root, command_word, normalize_path};

/// One profile member's install roots, checked as a run will copy them.
pub(super) struct InstallRootCheck<'a>
{
    pub(super) config: &'a ModConfigJson,
    pub(super) entry: &'a ProfileModEntry,
    pub(super) game_root: &'a Path,
    pub(super) profile_name: &'a str,
    pub(super) unread_plugin_folder: Option<&'a UnreadPluginFolder>,
}

/// The plugin folder the package places plugins in, on a game whose script
/// runtime loads them from another one. Both relative to the game folder.
pub(super) struct UnreadPluginFolder
{
    placed: String,
    loaded: String,
}

impl UnreadPluginFolder
{
    pub(super) fn of_game(game_root: &Path) -> Option<Self>
    {
        let layout = crate::workspace::script_runtime_layout(game_root)?;
        let loaded = crate::workspace::installed_plugin_folder(&layout)?;
        let in_game = |folder: &Path| {
            return folder
                .strip_prefix(game_root)
                .ok()
                .map(|relative| return relative.to_string_lossy().replace('\\', "/"));
        };
        return Some(Self { placed: in_game(&layout.plugins)?, loaded: in_game(&loaded)? });
    }
}

/// How many of a mod's install roots are enabled, and how many of those are
/// bootstrap roots a run skips.
pub(super) struct InstallRootCounts
{
    pub(super) deployable: usize,
    pub(super) bootstrap: usize,
}

/// Check each enabled install root a run copies. A root that leaves its
/// folder blocks the run, and a missing source is named: materialize
/// journals it and moves on, so the run would silently skip it. A source no
/// run may copy from (the game folder, the manager's own state) refuses the
/// run outright, forced or not.
pub(super) fn check_install_roots(check: &InstallRootCheck<'_>, outcome: &mut PreflightOutcome) -> Result<InstallRootCounts, AppError>
{
    let config = check.config;
    let source_root = config
        .source_root
        .clone()
        .unwrap_or_else(|| config.package.clone());
    let mut counts = InstallRootCounts {
        deployable: 0,
        bootstrap: 0,
    };
    for root in effective_install_roots(&config.install_roots, &check.entry.root_overrides)
    {
        // A root in the config is already the owner's selection: `optional`
        // records where it came from (an option/language/settings folder),
        // not whether a run copies it. Materialization deploys every
        // enabled root, so preflight must count it too.
        if !root.enabled
        {
            continue;
        }
        counts.deployable = counts.deployable.saturating_add(1);
        if root.kind.eq_ignore_ascii_case("bootstrap")
        {
            counts.bootstrap = counts.bootstrap.saturating_add(1);
            continue;
        }
        // The run refuses a root whose source or target leaves its folder,
        // but only on reaching it, after copying every root before it.
        let (Ok(relative), Ok(_)) = (
            path_from_package_root(&root.source),
            path_from_package_root(&root.target),
        ) else {
            outcome.blockers.push(format!(
                "{}: install root `{}` -> `{}` leaves its folder, and the run would refuse it part-way through copying; correct the root or its target override in this profile",
                config.id, root.source, root.target
            ));
            continue;
        };
        let source = if root.source == "."
        {
            source_root.clone()
        }
        else
        {
            source_root.join(relative)
        };
        if let Some(reason) = super::super::integrity::forbidden_copy_source(&source, check.game_root)
        {
            return Err(AppError::Usage(format!(
                "{}: install root `{}` copies from {}, {reason}; a run would copy the manager's own files, so even a forced run refuses it. Re-import the mod, or link its own working folder with dev-link",
                config.id,
                root.source,
                source.display()
            )));
        }
        if let Some(UnreadPluginFolder { placed, loaded }) = check.unread_plugin_folder
            && normalize_path(&root.target)
                .trim_end_matches('/')
                .eq_ignore_ascii_case(placed)
        {
            outcome.warnings.push(format!(
                "{}: install root `{}` installs into {placed}, but this game's script runtime loads plugins from {loaded}/ only; `profile-root-target {} {} {} {loaded}` moves it there",
                config.id,
                root.source,
                check.profile_name,
                config.id,
                command_word(&root.source)
            ));
        }
        if !source.exists()
        {
            outcome.warnings.push(format!(
                "{}: install root `{}` source is missing ({}) and the run would skip it",
                config.id,
                root.source,
                source.display()
            ));
        }
    }
    return Ok(counts);
}
