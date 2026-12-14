
/// Create a profile that mirrors the installed `modloader/` folders without
/// copying files. Matched manager mods are referenced; unmatched folders get a
/// local-package manifest whose `source_root` is the live game folder, so a run
/// is a no-op copy (and disabling the entry never deletes game files).
pub(crate) fn apply_adopt(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    merge: ProfileMerge,
) -> Result<AdoptApply, AppError>
{
    // A run's files in the game folder are not the user's installed mods.
    super::baseline::ensure_no_mods_in_place(game_root, "adopting the game folder's mods")?;
    let activate = activate.is_active();
    let merge = merge.is_merging();
    let report = collect_adopt_report(game_root)?;
    if report.candidates.is_empty()
    {
        return Err(AppError::Usage(
            "nothing to adopt: no managed mod folders found".to_string(),
        ));
    }
    let profile_name = safe_name(profile_name);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let existing_profile = if profile_path.exists()
    {
        if !merge
        {
            return Err(AppError::Usage(format!(
                "profile `{profile_name}` already exists; pass --merge to add missing folders to it"
            )));
        }
        Some(read_profile_json(&profile_path)?)
    }
    else
    {
        None
    };
    let priorities = read_modloader_priorities(game_root);
    // A folder the user switched off in ModLoader is adopted switched off:
    // the profile mirrors what the game loads.
    let load_rules = crate::planning::read_modloader_ini(game_root).map(|ini| {
        let active = crate::planning::modloader_active_profile(&ini);
        return crate::planning::ModLoaderLoadRules::for_profile(&ini, &active);
    });
    let state = state_directory(game_root);
    let local_configs = local_package_configs(game_root);
    let identity = has_adapter_identity_roots(game_root);
    let roots = if identity
    {
        AdoptRoots::Identity
    }
    else
    {
        AdoptRoots::ModLoader
    };
    let mut entries = existing_profile
        .as_ref()
        .map(|profile| profile.mods.clone())
        .unwrap_or_default();
    let existing_ids: BTreeSet<String> = entries
        .iter()
        .map(|entry| entry.id.to_ascii_lowercase())
        .collect();
    let mut matched = 0usize;
    let mut local = 0usize;
    let mut skipped_existing = 0usize;
    let mut identity_roots = 0usize;
    let mut added_ids: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in report.candidates.iter().enumerate()
    {
        let (config_path, is_local) = if let Some(id) = &candidate.matched_mod
        {
            let path = state.join("mods").join(id).join("mod.json");
            if merge && existing_ids.contains(&id.to_ascii_lowercase())
            {
                // The live folder matches an existing profile mod, but that
                // mod's roots may not own it (they can target the game root).
                // Give this profile an identity-root override instead of a
                // silent skip; the mod's own config is never changed.
                let adopted = adopt_existing_matched(AdoptMatchRequest {
                    state: &state,
                    candidate,
                    id,
                    roots,
                    entries: &mut entries,
                })?
                .is_some();
                identity_roots += usize::from(adopted);
                skipped_existing += usize::from(!adopted);
                continue;
            }
            if path.is_file()
            {
                (path, false)
            }
            else
            {
                (create_local_package(game_root, candidate)?, true)
            }
        }
        else
        {
            // An earlier merge already created this folder's local package.
            let existing = if merge
            {
                local_configs.get(&candidate.folder).filter(|path| path.is_file())
            }
            else
            {
                None
            };
            match existing
            {
                Some(path) => (path.clone(), true),
                None => (create_local_package(game_root, candidate)?, true),
            }
        };
        let id = config_id(&config_path).unwrap_or_else(|| safe_name(&candidate.folder));
        // A mod whose roots own several live folders matches each of them; the
        // profile holds it once.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if (merge && existing_ids.contains(&id.to_ascii_lowercase()))
            || !added_ids.insert(id.to_ascii_lowercase())
        {
            skipped_existing += 1;
            continue;
        }
        if is_local
        {
            local += 1;
        }
        else
        {
            matched += 1;
        }
        let load_order = priorities
            .as_ref()
            .map(|priorities| priorities.for_folder(&candidate.folder))
            .unwrap_or(BASE_LOAD_ORDER + index as i32);
        let mut root_overrides = BTreeMap::new();
        if !is_local
        {
            let live_folder_path = live_folder(candidate, roots);
            let overrides = identity_root_overrides(&config_path, &live_folder_path)?;
            for (source, target) in overrides
            {
                identity_roots += 1;
                root_overrides.insert(
                    source,
                    ProfileRootOverride {
                        enabled: None,
                        target: Some(target),
                    },
                );
            }
        }
        let skipped = load_rules
            .as_ref()
            .is_some_and(|rules| !roots.is_identity() && rules.skips(&candidate.folder));
        entries.push(ProfileModEntry {
            id,
            enabled: !skipped,
            load_order,
            config: config_path,
            root_overrides,
        });
    }
    let mut profile = existing_profile.unwrap_or_else(|| ProfileJson {
        name: profile_name.clone(),
        ..Default::default()
    });
    profile.mods = entries;
    profile.extra.insert(
        "adopted_from".to_string(),
        serde_json::Value::String(game_root.display().to_string()),
    );
    write_profile_json(game_root, &profile)?;
    if activate
    {
        set_active_profile(game_root, &profile_name)?;
    }
    return Ok(AdoptApply {
        profile: profile_name,
        matched,
        local,
        skipped_bootstrap: report.bootstrap.len() + report.root_asis.len(),
        skipped_direct: report.direct_changes.len(),
        skipped_existing,
        identity_roots,
    });
}

struct LocalPackageRoot
{
    target: String,
    kind: &'static str,
}

/// Whether an adapter points adopted roots at the live folders themselves.
#[derive(Clone, Copy)]
enum AdoptRoots
{
    Identity,
    ModLoader,
}

impl AdoptRoots
{
    fn is_identity(self) -> bool
    {
        return matches!(self, AdoptRoots::Identity);
    }
}

fn create_local_package(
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
        suffix += 1;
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
fn local_package_root(candidate: &AdoptCandidate, roots: AdoptRoots) -> LocalPackageRoot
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

fn config_id(path: &Path) -> Option<String>
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .map(str::to_string);
}

/// The game-relative folder an adoption candidate lives in. Identity adapters
/// list game-relative folders (`plugins`, `Mods/<name>`); SA lists the names of
/// folders under `modloader/`.
fn live_folder(candidate: &AdoptCandidate, roots: AdoptRoots) -> String
{
    let identity = roots.is_identity();
    if identity
    {
        return candidate.folder.clone();
    }
    return format!("modloader/{}", candidate.folder);
}

/// Adopted roots keep pointing at the live folder. On the identity adapters
/// that is the folder itself (`plugins/`, `scripts/`, `mods/`, `lml/`,
/// `Mods/<name>`), not a ModLoader sandbox that does not exist there.
fn has_adapter_identity_roots(game_root: &Path) -> bool
{
    return discover_install_at(game_root)
        .map(|install| install.adapter.has_adopt_identity_roots())
        .unwrap_or(false);
}
