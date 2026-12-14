//! Binding a profile to a save set and resolving the default vault an environment launch runs in.

use super::{ProfileJson, Path, AppError, load_profile_for_edit, write_profile_json, safe_name, read_save_set_index, SaveRootSource, state_directory, read_profile_json, is_save_set_present, create_save_set, NewSaveSetSource};

pub(crate) fn profile_save_set(profile: &ProfileJson) -> Option<String>
{
    return profile
        .extra
        .get("save_set")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .filter(|name| !name.trim().is_empty());
}

pub(crate) fn set_profile_save_set(
    game_root: &Path,
    profile_name: &str,
    set: Option<&str>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    match set
    {
        Some(set) =>
        {
            bind_profile_save_set(&mut profile, game_root, set)?;
        }
        None =>
        {
            profile.extra.remove("save_set");
        }
    }
    return write_profile_json(game_root, &profile);
}

/// Bind a profile to a save set, refusing one whose active revision is
/// machine state rather than save files.
pub(super) fn bind_profile_save_set(
    profile: &mut ProfileJson,
    game_root: &Path,
    set: &str,
) -> Result<(), AppError>
{
    let name = safe_name(set);
    // A set whose active revision is machine state (emulator/XVPE/
    // input-lab) cannot be materialized into a save root. Refuse the
    // binding instead of letting the next launch fail.
    let index = read_save_set_index(game_root, &name)?;
    if let Some(active) = index.active.as_deref()
        && let Some(revision) =
            index.revisions.iter().find(|revision| revision.id == active)
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .unwrap_or("save-file");
        if let Some(descriptor) =
            super::super::capture_bridge::capture_provider_descriptor(provider)
            && !descriptor.file_state
        {
            return Err(AppError::Usage(format!(
                "save set `{name}` active revision `{active}` was captured by `{}` and \
                 does not represent save files; it cannot be bound as a play set. \
                 Branch or capture a save-file revision and make it active first.",
                descriptor.kind
            )));
        }
    }
    profile.extra.insert(
        "save_set".to_string(),
        serde_json::Value::String(name),
    );
    return Ok(());
}

/// The implicit vault an environment launch uses before the user binds a set.
/// It is a normal save set: it can be unbound, shared or branched like any
/// other, and nothing else keys off the name.
pub(crate) fn default_vault_name(profile_name: &str) -> String
{
    return format!("vault-{}", safe_name(profile_name));
}

/// Resolve the save set an environment launch should run in. A profile's bound
/// set wins. Otherwise the default vault is created from the current live saves
/// exactly once and bound; later launches reuse it instead of re-inheriting
/// whatever happens to be live.
pub(crate) fn ensure_environment_vault(
    game_root: &Path,
    profile_name: &str,
    roots: &[SaveRootSource<'_>],
) -> Result<(String, bool), AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    if let Some(set) = profile_save_set(&profile)
    {
        return Ok((set, false));
    }
    let name = default_vault_name(profile_name);
    if is_save_set_present(game_root, &name)
    {
        set_profile_save_set(game_root, profile_name, Some(&name))?;
        return Ok((name, false));
    }
    create_save_set(
        game_root,
        &name,
        Some("Default vault for environment launches"),
        NewSaveSetSource::Live(roots),
    )?;
    set_profile_save_set(game_root, profile_name, Some(&name))?;
    return Ok((name, true));
}
