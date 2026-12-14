// check-test-coverage: allow-untested The environment and completion-gate tests exercise these units through the staleness they decide, and are named for that behavior.
//! The revision of everything a run reads to decide what a profile deploys.
use crate::prelude::*;
use sha2::{Digest, Sha256};

/// Profile keys only a launch or the UI reads: how the game starts, which
/// saves and online policy it runs with, and what the profile is called. None
/// changes what a run deploys, so setting one (a launch binds the default
/// save vault) leaves a built environment and a recorded deploy current. Any
/// key not named here stays in the revision.
const LAUNCH_ONLY_PROFILE_KEYS: &[&str] = &[
    "launch_args",
    "launch_env",
    "variant",
    "launch_executable",
    "save_set",
    "save_policy",
    "online_policy",
    "online_risk_acknowledged",
    "display_name",
    "description",
];

/// A revision of everything a run reads to decide what a profile deploys:
/// the profile itself (membership, order, `skip_files`, `winners`, root
/// overrides, patches; not its launch settings), each member's `mod.json`
/// and imported source tree, and the profile's `ModLoader` priority overrides.
/// The manager writes these files deterministically, so saving one unchanged
/// is not a change.
pub(crate) fn profile_inputs_revision(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    return inputs_revision_by(game_root, profile_name, ProfileForm::DeploymentKeys);
}

/// Whether `recorded` is still the profile's inputs revision. A revision
/// recorded before launch settings were left out hashed the profile file
/// whole; it still counts while that file is unchanged.
pub(crate) fn is_profile_inputs_revision_current(
    game_root: &Path,
    profile_name: &str,
    recorded: &str,
) -> bool
{
    return [ProfileForm::DeploymentKeys, ProfileForm::WholeFile]
        .into_iter()
        .any(|form| inputs_revision_by(game_root, profile_name, form).is_ok_and(|revision| revision == recorded));
}

/// The revision in the form recorded before launch settings were left out.
#[cfg(test)]
pub(crate) fn earlier_profile_inputs_revision(game_root: &Path, profile_name: &str) -> Result<String, AppError>
{
    return inputs_revision_by(game_root, profile_name, ProfileForm::WholeFile);
}

/// How the profile file enters the revision.
#[derive(Clone, Copy)]
enum ProfileForm
{
    /// Without the keys only a launch reads.
    DeploymentKeys,
    /// The file's bytes whole, as revisions recorded before named it.
    WholeFile,
}

fn inputs_revision_by(game_root: &Path, profile_name: &str, form: ProfileForm) -> Result<String, AppError>
{
    let state = state_directory(game_root);
    let path = state.join("profiles").join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let profile_bytes = match form
    {
        ProfileForm::DeploymentKeys => deployment_keys(&path)?,
        ProfileForm::WholeFile => fs::read(&path).with_context(|| format!("read profile {}", path.display()))?,
    };
    let mut hasher = Sha256::new();
    hasher.update(&profile_bytes);
    for entry in &profile.mods
    {
        let import_manifest = state
            .join("library")
            .join(safe_name(&entry.id))
            .join("import.json");
        for file in [&entry.config, &import_manifest]
        {
            hasher.update(b"\n");
            match fs::read(file)
            {
                Ok(bytes) => hasher.update(&bytes),
                Err(_) => hasher.update(b"missing"),
            }
        }
    }
    hasher.update(b"\nmodloader-priority\n");
    let overrides_path_value = super::modloader_priority::overrides_path(&state, profile_name);
    if let Ok(bytes) = fs::read(overrides_path_value)
    {
        hasher.update(&bytes);
    }
    let digest = hasher.finalize();
    return Ok(format!("sha256:{}", super::integrity::hex_lower(&digest)));
}

/// The profile file without the keys only a launch reads, re-serialized
/// compactly.
fn deployment_keys(path: &Path) -> Result<Vec<u8>, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let mut profile: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid profile json {}: {err}", path.display())))?;
    if let Some(fields) = profile.as_object_mut()
    {
        for key in LAUNCH_ONLY_PROFILE_KEYS
        {
            fields.remove(*key);
        }
    }
    return serde_json::to_vec(&profile)
        .map_err(|err| AppError::Tool(format!("serialize profile {}: {err}", path.display())));
}
