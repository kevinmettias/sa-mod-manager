// check-test-coverage: allow-untested The environment and completion-gate tests exercise these units through the staleness they decide, and are named for that behavior.
//! The revision of everything a run reads to decide what a profile deploys.
use crate::planning::deployment_strategy_identity;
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
/// and imported source tree, the profile's `ModLoader` priority overrides, and
/// the load-order and conflict strategies its game selects, a package strategy
/// with the module that executes it. The manager writes these files
/// deterministically, so saving one unchanged is not a change.
pub(crate) fn profile_inputs_revision(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    let strategies = deployment_strategy_identity(game_root);
    return inputs_revision_by(game_root, profile_name, RevisionForm::Strategies(&strategies.text));
}

/// Whether `recorded` is still the profile's inputs revision. One recorded
/// before strategies were named, or before launch settings were left out and
/// the profile file was hashed whole, still counts while what it hashed is
/// unchanged and the host's own strategies decide, as they did then.
pub(crate) fn is_profile_inputs_revision_current(
    game_root: &Path,
    profile_name: &str,
    recorded: &str,
) -> bool
{
    let strategies = deployment_strategy_identity(game_root);
    let mut forms = vec![RevisionForm::Strategies(&strategies.text)];
    if strategies.is_built_in
    {
        forms.extend([RevisionForm::DeploymentKeys, RevisionForm::WholeFile]);
    }
    return forms
        .into_iter()
        .any(|form| inputs_revision_by(game_root, profile_name, form).is_ok_and(|revision| revision == recorded));
}

/// The revision in the form recorded before launch settings were left out.
#[cfg(test)]
pub(crate) fn earlier_profile_inputs_revision(game_root: &Path, profile_name: &str) -> Result<String, AppError>
{
    return inputs_revision_by(game_root, profile_name, RevisionForm::WholeFile);
}

/// What a revision is made of beside the mods: today's form, and the ones
/// earlier versions recorded.
#[derive(Clone, Copy)]
enum RevisionForm<'a>
{
    /// The profile without the keys only a launch reads, and the strategies
    /// that decide its order and winners.
    Strategies(&'a str),
    /// The same without the strategies.
    DeploymentKeys,
    /// The profile file's bytes whole, without the strategies.
    WholeFile,
}

fn inputs_revision_by(game_root: &Path, profile_name: &str, form: RevisionForm<'_>) -> Result<String, AppError>
{
    let state = state_directory(game_root);
    let path = state.join("profiles").join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let profile_bytes = match form
    {
        RevisionForm::Strategies(_) | RevisionForm::DeploymentKeys => deployment_keys(&path)?,
        RevisionForm::WholeFile => fs::read(&path).with_context(|| format!("read profile {}", path.display()))?,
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
        // A source used where it lies (a dev link, an adopted folder) is edited
        // without any import record changing: its files, sizes and times
        // stand for its content.
        if let Some(source) = in_place_source(game_root, &entry.config)
        {
            hasher.update(b"\nin-place\n");
            hasher.update(in_place_fingerprint(&source).as_bytes());
        }
    }
    hasher.update(sa_mod_manager_packages::published_names::PRIORITY_FINGERPRINT_HEADING);
    let overrides_path_value = super::loader_priority::overrides_path(&state, profile_name);
    if let Ok(bytes) = fs::read(overrides_path_value)
    {
        hasher.update(&bytes);
    }
    if let RevisionForm::Strategies(strategies) = form
    {
        hasher.update(b"\nstrategies\n");
        hasher.update(strategies.as_bytes());
    }
    // In every form: a revision recorded before merges were deployed names a
    // deployment without them. With no merge plugin nothing is added.
    if let Some(plugins) = super::merging_plugins_revision(game_root)
    {
        hasher.update(b"\nmerge-plugins\n");
        hasher.update(plugins.as_bytes());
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

/// The source of a mod used where it lies: its `source_root` when that is not
/// in the manager's state folder, whose library holds every imported source.
fn in_place_source(game_root: &Path, config_path: &Path) -> Option<PathBuf>
{
    let config = read_mod_config_json(config_path).ok()?;
    return config
        .source_root
        .filter(|source| !crate::reporting::is_in_state_directory(source, game_root));
}

/// Each file of an in-place source with its size and modification time, in
/// path order: cheap to read, and any edit changes it.
fn in_place_fingerprint(source: &Path) -> String
{
    let files = if source.is_file()
    {
        vec![source.to_path_buf()]
    }
    else
    {
        let Ok(files) = collect_files_recursive(source) else {
            return "unreadable".to_string();
        };
        files
    };
    let mut lines: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let metadata = fs::metadata(file).ok()?;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_nanos());
            let relative = file.strip_prefix(source).unwrap_or(file);
            return Some(format!("{}|{}|{modified}", relative.display(), metadata.len()));
        })
        .collect();
    lines.sort();
    return lines.join("\n");
}
