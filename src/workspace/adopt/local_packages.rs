//! Local packages for unmatched folders, whose source is the live game folder itself.

use super::{log_info, Path, BTreeMap, PathBuf, state_directory, fs, read_capped, MAX_CONTROL_FILE_BYTES, AdoptCandidate, AppError, safe_name, unix_now, write_text_atomic, has_adapter_identity_roots, AdoptRoots, live_folder};

/// A clashing profile name is first suffixed with this number.
pub(super) const FIRST_SUFFIX: usize = 2;

/// Local packages already created for an adopted folder, keyed by folder name.
pub(super) fn local_package_configs(game_root: &Path) -> BTreeMap<String, PathBuf>
{
    let state = state_directory(game_root);
    let mut map = BTreeMap::new();
    let Ok(entries) = fs::read_dir(state.join("local-packages")) else {
        return map;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let Ok(text) = read_capped(
            &entry.path().join("manifest.json"),
            MAX_CONTROL_FILE_BYTES,
        ) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let folder = value.get("folder").and_then(serde_json::Value::as_str);
        let id = value.get("id").and_then(serde_json::Value::as_str);
        if let (Some(folder), Some(id)) = (folder, id)
        {
            map.insert(
                folder.to_string(),
                state.join("mods").join(id).join("mod.json"),
            );
        }
    }
    return map;
}

pub(super) struct LocalPackageRoot
{
    pub(super) target: String,
    pub(super) kind: &'static str,
}

pub(super) fn create_local_package(
    game_root: &Path,
    candidate: &AdoptCandidate,
) -> Result<PathBuf, AppError>
{
    let state = state_directory(game_root);
    let base = safe_name(&format!("local_{}", candidate.folder));
    let mut id = base.clone();
    let mut suffix = FIRST_SUFFIX;
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    while state.join("mods").join(&id).exists()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || state.join("local-packages").join(&id).exists()
    {
        id = format!("{base}_{suffix}");
        suffix = suffix.saturating_add(1);
    }
    let manifest_dir = state.join("local-packages").join(&id);
    fs::create_dir_all(&manifest_dir)?;
    let manifest = serde_json::json!({
        "version": 1,
        "id": id,
        "name": candidate.folder,
        "source": candidate.path,
        "folder": candidate.folder,
        "files": candidate.files,
        "bytes": candidate.bytes,
        "created_unix": unix_now(),
    });
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize local package: {err}")))?;
    write_text_atomic(&manifest_dir.join("manifest.json"), &format!("{text}\n"))?;

    let config_dir = state.join("mods").join(&id);
    fs::create_dir_all(&config_dir)?;
    let identity = has_adapter_identity_roots(game_root);
    let roots = if identity
    {
        AdoptRoots::Identity
    }
    else
    {
        AdoptRoots::ModLoader
    };
    let package_root = local_package_root(candidate, roots);
    let target = package_root.target;
    let kind = package_root.kind;
    // "modloader-folder" is an SA shape; an adopted GTA folder is a mixed tree.
    let shape = if identity { "mixed" } else { "modloader-folder" };
    let config = serde_json::json!({
        "version": 1,
        "id": id,
        "name": candidate.folder,
        "package": candidate.path,
        "source_root": candidate.path,
        "enabled": true,
        "shape": shape,
        "review": "auto",
        "install_roots": [{
            "source": ".",
            "target": target,
            "kind": kind,
            "enabled": true,
            "optional": false
        }]
    });
    let config_text = serde_json::to_string_pretty(&config)
        .map_err(|err| AppError::Tool(format!("serialize adopted mod: {err}")))?;
    let config_path = config_dir.join("mod.json");
    write_text_atomic(&config_path, &format!("{config_text}\n"))?;
    log_info!("adopted local package {} from {}", id, candidate.path);
    return Ok(config_path);
}

/// Where an adopted live folder should materialize. It is an identity root (the
/// source already is the destination), so a run skips identical files instead
/// of copying them.
pub(super) fn local_package_root(candidate: &AdoptCandidate, roots: AdoptRoots) -> LocalPackageRoot
{
    let identity = roots.is_identity();
    let kind = if !identity
    {
        "modloader"
    }
    else
    {
        match candidate.folder.as_str()
        {
            "plugins" => "plugin",
            "scripts" => "scripts",
            _ => "direct_managed",
        }
    };
    return LocalPackageRoot { target: live_folder(candidate, roots), kind };
}
