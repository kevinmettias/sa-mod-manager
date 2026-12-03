use crate::prelude::{
    AppError, Path, Serialize, collect_files_recursive, destination_is_identical,
    effective_install_roots, install_root_destination, is_runtime_layer_file, path_from_package_root,
    read_mod_config_json,
};
use crate::workspace::load_profile_for_edit;

/// One runtime/bootstrap file a profile expects someone to install by hand.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapFilePlan
{
    pub(crate) mod_id: String,
    pub(crate) source: String,
    /// Game-relative destination (forward slashes).
    pub(crate) destination: String,
    pub(crate) exists: bool,
    /// The destination already holds exactly these bytes.
    pub(crate) identical: bool,
    /// `bootstrap root` or `runtime-layer file` — why a run will not copy it.
    pub(crate) reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapPlanReport
{
    pub(crate) profile: String,
    pub(crate) files: Vec<BootstrapFilePlan>,
    pub(crate) present: usize,
    pub(crate) identical: usize,
    pub(crate) missing: usize,
}

/// The exact runtime-layer files a run will not copy for this profile, with
/// their sources and destinations. Read-only: this turns "install that layer by
/// hand" into concrete copy steps without taking ownership of the runtime.
pub(crate) fn collect_bootstrap_plan(
    game_root: &Path,
    profile_name: &str,
) -> Result<BootstrapPlanReport, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut files = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else
        {
            continue;
        };
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if !root.enabled
            {
                continue;
            }
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(path_from_package_root(&root.source)?)
            };
            if !source.exists()
            {
                continue;
            }
            let target_root = game_root.join(path_from_package_root(&root.target)?);
            let bootstrap_root = root.kind.eq_ignore_ascii_case("bootstrap");
            let single_file = source.is_file();
            let candidates = if single_file {
                vec![source.clone()]
            } else {
                collect_files_recursive(&source).unwrap_or_default()
            };
            collect_root_files(CollectRootFiles {
                entry: &entry.id,
                files: &candidates,
                source: &source,
                target_root: &target_root,
                game_root,
                bootstrap_root,
                single_file,
                plan: &mut files,
            });
        }
    }
    files.sort_by(|left, right| {
        left.mod_id
            .cmp(&right.mod_id)
            .then_with(|| left.destination.cmp(&right.destination))
    });
    let identical = files.iter().filter(|file| file.identical).count();
    let present = files.iter().filter(|file| file.exists).count();
    let missing = files.len().saturating_sub(present);
    return Ok(BootstrapPlanReport {
        profile: profile_name.to_string(),
        files,
        present,
        identical,
        missing,
    });
}

struct CollectRootFiles<'a>
{
    entry: &'a str,
    files: &'a [std::path::PathBuf],
    source: &'a Path,
    target_root: &'a Path,
    game_root: &'a Path,
    bootstrap_root: bool,
    single_file: bool,
    plan: &'a mut Vec<BootstrapFilePlan>,
}

fn collect_root_files(request: CollectRootFiles<'_>)
{
    for file in request.files.iter().filter(|file| file.is_file())
    {
        let runtime_file = is_runtime_layer_file(file);
        if !request.bootstrap_root && !runtime_file
        {
            continue;
        }
        let destination = install_root_destination(
            file,
            request.source,
            request.target_root,
            request.single_file,
        );
        let exists = destination.exists();
        let identical = exists
            && destination_is_identical(file, &destination, request.game_root).unwrap_or(false);
        request.plan.push(BootstrapFilePlan {
            mod_id: request.entry.to_string(),
            source: file.display().to_string(),
            destination: destination
                .strip_prefix(request.game_root)
                .unwrap_or(&destination)
                .to_string_lossy()
                .replace('\\', "/"),
            exists,
            identical,
            reason: if request.bootstrap_root
            {
                "bootstrap root".to_string()
            }
            else
            {
                "runtime-layer file".to_string()
            },
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::{ProfileJson, ProfileModEntry, fs, unix_now};
    use std::collections::BTreeMap;
    use std::env;

    #[test]
    fn the_plan_names_runtime_files_and_their_state()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-plan-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("d3d9.dll"), b"proxy").expect("write fixture");
        fs::write(source.join("script.cs"), b"script").expect("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"proxy").expect("write fixture");
        let state = crate::prelude::state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).expect("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: 100,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).expect("write profile");

        let plan = collect_bootstrap_plan(&root, "p").expect("plan");
        assert_eq!(plan.files.len(), 2, "the bootstrap root contributes both files");
        let installed = plan
            .files
            .iter()
            .find(|file| file.destination == "d3d9.dll")
            .expect("d3d9");
        assert!(installed.exists && installed.identical);
        let script = plan
            .files
            .iter()
            .find(|file| file.destination == "script.cs")
            .expect("script");
        assert!(!script.exists);
        assert_eq!(plan.present, 1);
        assert_eq!(plan.identical, 1);
        assert_eq!(plan.missing, 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
