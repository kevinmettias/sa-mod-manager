use crate::prelude::*;

/// An imported library mod as the CLI and UI see it.
#[derive(Clone, Serialize)]
pub(crate) struct ImportedMod
{
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) source_root: Option<String>,
    pub(crate) shape: Option<String>,
    pub(crate) review: Option<String>,
    pub(crate) roots: Vec<ModInstallRootJson>,
    pub(crate) manual_payloads: Vec<ManualPayload>,
    pub(crate) package_metadata: Vec<PackageMetadata>,
    pub(crate) available_options: Vec<String>,
    pub(crate) notes: Vec<String>,
    pub(crate) profiles: Vec<String>,
    pub(crate) import_files: Option<usize>,
    pub(crate) import_bytes: Option<u64>,
}

pub(crate) fn list_imported_mods(game_root: &Path) -> Result<Vec<ImportedMod>, AppError>
{
    let state = state_directory(game_root);
    let profiles = profile_membership(&state)?;
    let mut mods = Vec::new();
    let Ok(entries) = fs::read_dir(state.join("mods")) else {
        return Ok(mods);
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let config_path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&config_path) else {
            continue;
        };
        let import = read_import_manifest(
            &state
                .join("library")
                .join(&config.id)
                .join("import.json"),
        )
        .ok();
        let mut member_of: Vec<String> = profiles
            .iter()
            .filter(|(_, ids)| ids.iter().any(|id| id == &config.id))
            .map(|(profile, _)| profile.clone())
            .collect();
        member_of.sort();
        mods.push(ImportedMod {
            id: config.id,
            package: config.package.display().to_string(),
            source_root: config
                .source_root
                .as_ref()
                .map(|path| path.display().to_string()),
            shape: config.shape,
            review: config.review,
            roots: config.install_roots,
            manual_payloads: config.manual_payloads,
            package_metadata: config.package_metadata,
            available_options: config.available_options,
            notes: config.notes,
            profiles: member_of,
            import_files: import.as_ref().map(|manifest| manifest.file_count),
            import_bytes: import.as_ref().map(|manifest| manifest.total_bytes),
        });
    }
    mods.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(mods);
}

pub(crate) fn inspect_imported_mod(
    game_root: &Path,
    mod_id: &str,
) -> Result<Option<ImportedMod>, AppError>
{
    let id = safe_name(mod_id);
    let mut mods = list_imported_mods(game_root)?;
    let found = mods.iter().position(|item| item.id == id);
    return Ok(found.map(|index| mods.remove(index)));
}

fn profile_membership(state: &Path) -> Result<Vec<(String, Vec<String>)>, AppError>
{
    let mut profiles = Vec::new();
    let Ok(entries) = fs::read_dir(state.join("profiles")) else {
        return Ok(profiles);
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if path.extension().and_then(OsStr::to_str) != Some("json")
        {
            continue;
        }
        let Ok(profile) = read_profile_json(&path) else {
            continue;
        };
        profiles.push((
            profile.name,
            profile.mods.into_iter().map(|member| member.id).collect(),
        ));
    }
    return Ok(profiles);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn lists_imported_mods_and_profile_membership()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-imported-mods-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("probe");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::create_dir_all(state.join("library").join("probe")).expect("create fixture");
        fs::write(
            mod_dir.join("mod.json"),
            r#"{"version":1,"id":"probe","package":"x","enabled":true,"install_roots":[{"source":"files","target":"modloader/Probe","kind":"modloader","enabled":true,"optional":false}]}"#,
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"probe","enabled":true,"load_order":100,"config":"x"}]}"#,
        )
        .expect("write fixture");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":10}"#,
        )
        .expect("write fixture");

        let mods = list_imported_mods(&root).expect("list");
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].id, "probe");
        assert_eq!(mods[0].profiles, vec!["p".to_string()]);
        assert_eq!(mods[0].import_files, Some(2));
        assert!(inspect_imported_mod(&root, "probe").expect("inspect").is_some());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
