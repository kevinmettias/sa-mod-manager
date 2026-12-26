//! Read-only checks before a managed session: the revision, an active session, cloud sync, changes made outside the manager and compatibility warnings.

use sha2::{Digest, Sha256};
use super::super::save_sets::{
    SaveRootSource, manifest_differences,
    manifest_for_roots, read_save_set_index,
    is_revision_present,
};
use super::{SaveSession, Serialize, AppError, active_session, find_reparse_points, Path, list_sessions, state_directory, fs, read_profile_json};

pub(crate) fn preflight_save_session(
    request: SessionPreflight<'_>,
) -> Result<SaveSessionPreflight, AppError>
{
    let SessionPreflight {
        game_root,
        save_set,
        revision,
        roots,
        profile,
    } = request;
    let index = read_save_set_index(game_root, save_set)?;
    let Some(revision) = super::super::save_sets::find_revision(&index, revision) else {
        return Err(AppError::Usage(format!(
            "save set `{save_set}` has no revision `{}`",
            revision.unwrap_or("(active)")
        )));
    };
    if !is_revision_present(game_root, save_set, &revision.id)
    {
        return Err(AppError::Usage(format!(
            "save revision `{}` is missing its stored files",
            revision.id
        )));
    }
    if let Some(active) = active_session(game_root)
    {
        return Err(AppError::Usage(busy_session_message(&active)));
    }
    // Cloud-sync clients materialize placeholders as reparse points even when
    // the path itself has no cloud-specific name, so inspect the trees too.
    let mut cloud_sync = roots
        .iter()
        .any(|root| is_cloud_path(&root.path.to_string_lossy()));
    if !cloud_sync
    {
        cloud_sync = roots.iter().any(|root| {
            find_reparse_points(root.path)
                .map(|points| !points.is_empty())
                .unwrap_or(false)
        });
    }
    let actual_manifests = manifest_for_roots(game_root, roots)?;
    let mut external_changes = index
        .last_live
        .as_ref()
        .map(|expected| manifest_differences(expected, &actual_manifests))
        .unwrap_or_default();
    // The folder holds this set's line when it holds what the set last left
    // there; a set never played (created empty or from another set) owns none.
    let mut live_owned = index.last_live.is_some() && external_changes.is_empty();
    let mut warnings = game_version_warnings(game_root, save_set);
    // A session leaves its saves in the save folder, so the folder holds the
    // line of whichever set played last. Exactly that set's saves are a switch
    // of line, not a change made outside the manager: that set already
    // captured them, and this session swaps its own in.
    if !external_changes.is_empty()
    {
        let holders = other_sets_holding_live(game_root, save_set, &actual_manifests);
        if !holders.is_empty()
        {
            external_changes.clear();
            live_owned = true;
            if holders.len() == 1
            {
                let holder = holders.first().map(String::as_str).unwrap_or("");
                warnings.push(format!(
                    "the save folder holds save set `{holder}`'s saves; this session swaps in `{save_set}`'s (`{holder}` keeps its own)"
                ));
            }
            else
            {
                warnings.push(format!(
                    "the save folder holds saves from save sets `{}`; this session swaps in `{save_set}`'s (each keeps its own)",
                    holders.join("`, `")
                ));
            }
        }
    }
    let mod_configuration_warnings_value = mod_configuration_warnings(game_root, save_set, profile);
    warnings.extend(mod_configuration_warnings_value);
    return Ok(SaveSessionPreflight {
        revision: revision.id.clone(),
        cloud_sync,
        external_changes,
        live_owned,
        warnings,
    });
}

/// Why an open session blocks a new one and what ends it. An abandoned session
/// is recovered before this check, so one still open has a process behind it.
pub(super) fn busy_session_message(active: &SaveSession) -> String
{
    use super::super::transaction::is_process_alive_with_identity;
    let game_running = active
        .game
        .pid
        .filter(|pid| is_process_alive_with_identity(*pid, active.game.pid_start));
    let owner_running = active
        .owner_pid
        .filter(|pid| is_process_alive_with_identity(*pid, active.owner_pid_start));
    let reason = match (game_running, owner_running)
    {
        (Some(pid), _) => format!(
            "the game an earlier launch started is still running (process {pid}); close it, \
             and its saves are put back when it exits"
        ),
        (None, Some(pid)) => format!(
            "the manager process {pid} that started it is still closing it; wait a moment and \
             launch again"
        ),
        (None, None) => "it could not be recovered automatically; run `sa-mod-manager saves \
                         session recover` for this game and launch again"
            .to_string(),
    };
    return format!(
        "another managed save session is active (`{}`): {reason}",
        active.session_id
    );
}

pub(super) fn is_cloud_path(path: &str) -> bool
{
    let lower = path.to_ascii_lowercase();
    return lower.contains("onedrive") || lower.contains("dropbox") || lower.contains("google drive");
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionPreflight
{
    /// Whether the save folder holds this set's line, or another set's.
    pub(crate) live_owned: bool,
    pub(crate) revision: String,
    pub(crate) cloud_sync: bool,
    pub(crate) external_changes: Vec<String>,
    /// Non-blocking compatibility warnings: the set was last used with a
    /// different game variant or executable revision.
    pub(crate) warnings: Vec<String>,
}

/// Read-only checks before a managed session or a UI confirmation prompt:
/// revision existence, an already-active session, cloud paths and changes made
/// outside the manager. Nothing is written.
/// The save set and live roots a preflight examines.
pub(crate) struct SessionPreflight<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) save_set: &'a str,
    pub(crate) revision: Option<&'a str>,
    pub(crate) roots: &'a [SaveRootSource<'a>],
    pub(crate) profile: Option<&'a str>,
}

/// Warn when the same profile changed its mod configuration since the set was
/// last used there. Sharing a set across profiles is expected, so only the same
/// profile's configuration is compared.
pub(super) fn mod_configuration_warnings(
    game_root: &Path,
    save_set: &str,
    profile: Option<&str>,
) -> Vec<String>
{
    let Some(profile) = profile else {
        return Vec::new();
    };
    let Some(previous) = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.save_set == save_set && session.profile == profile)
        .max_by_key(|session| session.updated_unix)
    else
    {
        return Vec::new();
    };
    let Some(previous_configuration) = previous.revisions.configuration.as_deref() else {
        return Vec::new();
    };
    let Some(current_configuration) = profile_configuration_hash(game_root, profile) else {
        return Vec::new();
    };
    if previous_configuration == current_configuration
    {
        return Vec::new();
    }
    return vec![format!(
        "save set `{save_set}` was last used with a different mod configuration for profile \
         `{profile}`; mod-dependent saves may not load as expected"
    )];
}

/// Hash the profile file and each member's `mod.json`, so a session records the
/// configuration (options, patches, roots, review) it ran with.
pub(super) fn profile_configuration_hash(game_root: &Path, profile: &str) -> Option<String>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let profile_bytes = fs::read(&path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&profile_bytes);
    if let Ok(profile) = read_profile_json(&path)
    {
        for entry in &profile.mods
        {
            hasher.update(entry.id.as_bytes());
            if let Ok(bytes) = fs::read(&entry.config)
            {
                hasher.update(&bytes);
            }
        }
    }
    let digest = hasher.finalize();
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return Some(format!("sha256:{hex}"));
}

/// Warn when a set's most recent session ran a different game variant or
/// executable revision. Save layouts can differ between shipped versions, so
/// this is recorded and shown, but it does not block: the user may know the
/// saves are compatible.
pub(super) fn game_version_warnings(game_root: &Path, save_set: &str) -> Vec<String>
{
    let Some(current) = super::super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()
    else
    {
        return Vec::new();
    };
    let Some(previous) = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.save_set == save_set)
        .max_by_key(|session| session.updated_unix)
    else
    {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    if let Some(previous_variant) = previous.game.variant.as_deref()
        && previous_variant != current.variant
    {
        warnings.push(format!(
            "save set `{save_set}` was last used with game variant `{previous_variant}`; \
             this launch uses `{}`",
            current.variant
        ));
    }
    let current_revision = current
        .exe_fingerprint
        .clone()
        .or_else(|| current.build_id.map(|build| format!("steam build {build}")));
    if let (Some(previous_executable), Some(current_executable)) =
        (previous.revisions.executable.as_deref(), current_revision.as_deref())
        && previous_executable != current_executable
    {
        warnings.push(format!(
            "save set `{save_set}` was last used with executable `{previous_executable}`; \
             this launch uses `{current_executable}`"
        ));
    }
    return warnings;
}

/// Every other save set of this game whose recorded live saves are exactly what
/// the save folder holds now: sets whose sessions last left their saves there.
fn other_sets_holding_live(
    game_root: &Path,
    save_set: &str,
    actual: &[super::super::save_sets::SaveRootManifest],
) -> Vec<String>
{
    let Ok(sets) = super::super::save_sets::list_save_sets(game_root) else
    {
        return Vec::new();
    };
    return sets
        .into_iter()
        .filter(|set| set.name != save_set)
        .filter(|set| {
            return read_save_set_index(game_root, &set.name)
                .ok()
                .and_then(|index| index.last_live)
                .is_some_and(|recorded| manifest_differences(&recorded, actual).is_empty());
        })
        .map(|set| set.name)
        .collect();
}
