// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the inspected mod under judgment is what this names.
#[cfg(test)]
const SAMPLE_IMPORT_FILES: usize = 2;

/// An imported library mod as the CLI and UI see it.
#[derive(Clone, Serialize)]
pub(crate) struct ImportedMod
{
    pub(crate) id: String,
    pub(crate) display: EffectiveDisplay,
    pub(crate) package: String,
    pub(crate) source_root: Option<String>,
    pub(crate) shape: Option<PackageShape>,
    pub(crate) review: Option<crate::model::ReviewState>,
    pub(crate) roots: Vec<ModInstallRootJson>,
    pub(crate) manual_payloads: Vec<ManualPayload>,
    /// Game files each external step declares it writes (OpenIV manifests),
    /// filled in by `inspect_imported_mod`, not by the bulk list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) step_targets: Vec<ImportedStepTarget>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) unreadable_manual_steps: Vec<String>,
    pub(crate) package_metadata: Vec<PackageMetadata>,
    pub(crate) available_options: Vec<String>,
    /// Option sources the stored plan selected; empty when none are chosen.
    pub(crate) included_options: Vec<String>,
    pub(crate) notes: Vec<String>,
    /// Incompatibilities the package's own readme declares.
    pub(crate) readme_conflicts: Vec<ReadmeConflictEntry>,
    pub(crate) profiles: Vec<String>,
    pub(crate) import_files: Option<usize>,
    pub(crate) import_bytes: Option<u64>,
}

pub(crate) fn list_imported_mods(game_root: &Path) -> Result<Vec<ImportedMod>, AppError>
{
    let state = state_directory(game_root);
    let profiles = profile_membership(&state)?;
    let display_records = read_display_meta(&state);
    let mod_meta = read_mod_meta(&state);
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
        let display = effective_display(
            &state,
            &config,
            display_records.get(&config.id),
            mod_meta.get(&config.id),
        );
        mods.push(ImportedMod {
            id: config.id,
            display,
            package: config.package.display().to_string(),
            source_root: config
                .source_root
                .as_ref()
                .map(|path| path.display().to_string()),
            shape: config.shape,
            review: config.review,
            roots: config.install_roots,
            manual_payloads: config.manual_payloads,
            step_targets: Vec::new(),
            unreadable_manual_steps: Vec::new(),
            package_metadata: config.package_metadata,
            available_options: config.available_options,
            included_options: config.included_options,
            notes: config.notes,
            readme_conflicts: config.readme_conflicts,
            profiles: member_of,
            import_files: import.as_ref().map(|manifest| manifest.file_count),
            import_bytes: import.as_ref().map(|manifest| manifest.total_bytes),
        });
    }
    mods.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(mods);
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

/// One game file an `.oiv` manual step declares it writes.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportedStepTarget
{
    /// Package-relative path of the `.oiv` that writes it.
    pub(crate) file: String,
    pub(crate) archive: String,
    pub(crate) destination: String,
}

pub(crate) fn inspect_imported_mod(
    game_root: &Path,
    mod_id: &str,
) -> Result<Option<ImportedMod>, AppError>
{
    let id = safe_name(mod_id);
    let mut mods = list_imported_mods(game_root)?;
    let Some(found) = mods.iter().position(|item| item.id == id) else {
        return Ok(None);
    };
    let mut item = mods.remove(found);
    enrich_step_targets(&mut item, &crate::game::GameContext::resolve(game_root));
    return Ok(Some(item));
}

/// Read the manifest of each installer package among the steps so `mod info`
/// can show what the step writes; a failed read is named instead of silently
/// dropping targets.
fn enrich_step_targets(item: &mut ImportedMod, context: &crate::game::GameContext)
{
    let Some(source_root) = item.source_root.as_ref() else {
        return;
    };
    let source_root = PathBuf::from(source_root);
    for payload in &item.manual_payloads
    {
        // Removal and save steps do not compete for a game file.
        let excluded_step = payload.tool == "uninstall" || payload.tool == "game saves";
        if excluded_step || !context.is_installer_package_path(&payload.path)
        {
            continue;
        }
        match inspect_oiv_package(&source_root.join(&payload.path))
        {
            Ok(summary) =>
            {
                for target in summary.targets
                {
                    item.step_targets.push(ImportedStepTarget {
                        file: payload.path.clone(),
                        archive: target.archive,
                        destination: target.destination,
                    });
                }
            }
            Err(_) => item.unreadable_manual_steps.push(payload.path.clone()),
        }
    }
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
        fs::create_dir_all(&mod_dir).fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::create_dir_all(state.join("library").join("probe")).fixture("create fixture");
        fs::write(
            mod_dir.join("mod.json"),
            r#"{"version":1,"id":"probe","package":"x","enabled":true,"install_roots":[{"source":"files","target":"modloader/Probe","kind":"modloader","enabled":true,"optional":false}]}"#,
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"probe","enabled":true,"load_order":100,"config":"x"}]}"#,
        )
        .fixture("write fixture");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":10}"#,
        )
        .fixture("write fixture");

        let mods = list_imported_mods(&root).fixture("list");
        assert_eq!(mods.len(), 1);
        let probe = mods.first().fixture("one imported mod");
        assert_eq!(probe.id, "probe");
        assert_eq!(probe.profiles, vec!["p".to_string()]);
        assert_eq!(probe.import_files, Some(SAMPLE_IMPORT_FILES));
        assert!(inspect_imported_mod(&root, "probe").fixture("inspect").is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn mod_info_enriches_openiv_steps_with_declared_targets()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-step-targets-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("probe");
        let source = state.join("library").join("probe").join("source");
        let assembly_dir = source.join("step.oiv");
        fs::create_dir_all(&assembly_dir).fixture("create fixture");
        fs::write(
            assembly_dir.join("assembly.xml"),
            r#"<package><content><archive path="common.rpf"><add source="x">/data/x.meta</add></archive></content></package>"#,
        )
        .fixture("write fixture");
        fs::create_dir_all(&mod_dir).fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").fixture("write fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "probe",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [],
            "manual_payloads": [
                {"path": "step.oiv", "tool": "OpenIV", "reason": "r"},
                {"path": "missing.oiv", "tool": "OpenIV", "reason": "r"},
            ]
        });
        fs::write(
            mod_dir.join("mod.json"),
            serde_json::to_string_pretty(&config).fixture("serialize"),
        )
        .fixture("write fixture");

        let item = inspect_imported_mod(&root, "probe")
            .fixture("the test fixture is created before this assertion reads it")
            .fixture("the mod is imported");
        assert_eq!(item.step_targets.len(), 1);
        let target = item.step_targets.first().fixture("one declared step target");
        assert_eq!(target.file, "step.oiv");
        assert_eq!(target.archive, "common.rpf");
        assert_eq!(target.destination, "data/x.meta");
        assert_eq!(item.unreadable_manual_steps, vec!["missing.oiv".to_string()]);
        fs::remove_dir_all(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }
}
