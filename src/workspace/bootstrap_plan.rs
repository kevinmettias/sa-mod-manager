// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, BTreeMap, BTreeSet, Path, PathBuf, RootShape, Serialize, collect_files_recursive, destination_is_identical,
    effective_install_roots, install_root_destination, is_runtime_layer_file, path_from_package_root,
    read_mod_config_json,
};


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
    /// A run never copies it, and the install command skips the game executable.
    pub(crate) installable: bool,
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

/// One file found under an enabled install root, before its on-disk state is
/// checked. The profile plan and the install command share this enumeration so
/// they can never disagree about what a run refuses to copy.
#[derive(Clone, Debug)]
pub(crate) struct PlannedBootstrapFile
{
    pub(crate) mod_id: String,
    pub(crate) source: PathBuf,
    pub(crate) destination: PathBuf,
    pub(crate) reason: String,
    pub(crate) installable: bool,
}

/// Enumerate the bootstrap-root and runtime-layer files of one mod config.
pub(crate) fn plan_bootstrap_files(
    game_root: &Path,
    mod_id: &str,
    config: &crate::prelude::ModConfigJson,
    overrides: &BTreeMap<String, crate::prelude::ProfileRootOverride>,
) -> Result<Vec<PlannedBootstrapFile>, AppError>
{
    let source_root = config
        .source_root
        .clone()
        .unwrap_or_else(|| config.package.clone());
    let mut planned = Vec::new();
    // A file two roots reach (a release folder, and the loader proxy inside it
    // as its own bootstrap root) is one file to install, listed once.
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for root in effective_install_roots(&config.install_roots, overrides)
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
        for file in candidates.iter().filter(|file| file.is_file())
        {
            let runtime_file = is_runtime_layer_file(file);
            if !bootstrap_root && !runtime_file
            {
                continue;
            }
            // Loader-proxy DLLs and game executables are found by the Windows
            // loader beside the executable, so their only working destination
            // is the game root. Mirroring one into `modloader/<mod>/` (or any
            // other install target) would install a file the game never loads.
            let planned_file = planned_bootstrap_destination(BootstrapTarget {
                file,
                source: &source,
                target_root: &target_root,
                single_file,
                game_root,
                runtime_file,
            });
            // Nothing is installed into the manager's own state folder, which a
            // package zipped from a whole game folder carries.
            let installable = !is_game_executable(file)
                && !crate::reporting::is_in_state_directory(&planned_file.path, game_root);
            let key = (
                file.display().to_string().to_ascii_lowercase(),
                planned_file.path.display().to_string().to_ascii_lowercase(),
            );
            if !seen.insert(key)
            {
                continue;
            }
            planned.push(PlannedBootstrapFile {
                mod_id: mod_id.to_string(),
                source: file.clone(),
                destination: planned_file.path,
                reason: planned_file.reason,
                installable,
            });
        }
    }
    return Ok(planned);
}

/// One bootstrap file and the roots it may be planned into.
struct BootstrapTarget<'a>
{
    file: &'a Path,
    source: &'a Path,
    target_root: &'a Path,
    single_file: bool,
    game_root: &'a Path,
    runtime_file: bool,
}

/// Where one bootstrap file is installed and why.
struct PlannedDestination
{
    path: PathBuf,
    reason: String,
}

fn planned_bootstrap_destination(target: BootstrapTarget<'_>) -> PlannedDestination
{
    let BootstrapTarget {
        file,
        source,
        target_root,
        single_file,
        game_root,
        runtime_file,
    } = target;
    if !runtime_file
    {
        return PlannedDestination {
            path: install_root_destination(
                file,
                source,
                target_root,
                if single_file
                {
                    RootShape::SingleFile
                }
                else
                {
                    RootShape::Tree
                },
            ),
            reason: "bootstrap root".to_string(),
        };
    }
    let reason = if is_game_executable(file)
    {
        "game executable — never installed automatically; applying it by hand replaces the game binary"
    }
    else
    {
        "runtime-layer file (loads from the game root)"
    };
    return PlannedDestination {
        path: game_root.join(file.file_name().unwrap_or_default()),
        reason: reason.to_string(),
    };
}

/// The exact runtime-layer files a run will not copy for this profile, with
/// their sources and destinations. Read-only: this turns "install that layer by
/// hand" into concrete copy steps without taking ownership of the runtime.
pub(crate) fn collect_bootstrap_plan(
    game_root: &Path,
    profile_name: &str,
) -> Result<BootstrapPlanReport, AppError>
{
pub(crate)     use crate::workspace::load_profile_for_edit;
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut files = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else
        {
            continue;
        };
        for file in plan_bootstrap_files(game_root, &entry.id, &config, &entry.root_overrides)?
        {
            let exists = file.destination.exists();
            let identical = exists
                && destination_is_identical(&file.source, &file.destination, game_root)
                    .unwrap_or(false);
            files.push(BootstrapFilePlan {
                mod_id: file.mod_id,
                source: file.source.display().to_string(),
                destination: display_destination(game_root, &file.destination),
                exists,
                identical,
                reason: file.reason,
                installable: file.installable,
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

fn display_destination(game_root: &Path, destination: &Path) -> String
{
    return destination
        .strip_prefix(game_root)
        .unwrap_or(destination)
        .to_string_lossy()
        .replace('\\', "/");
}

fn is_game_executable(file: &Path) -> bool
{
    let Some(name) = file.file_name().and_then(|name| name.to_str()) else
    {
        return false;
    };
    return crate::constants::game_executable_names()
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name));
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    /// Fixture values: the bootstrap plan under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_FILE_COUNT: usize = 3;
    const SAMPLE_PRESENT: usize = 2;
    const WAIT_ATTEMPTS: usize = 50;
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
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("d3d9.dll"), b"proxy").fixture("write fixture");
        fs::write(source.join("script.cs"), b"script").fixture("write fixture");
        fs::write(source.join("gta_sa.exe"), b"modified").fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("d3d9.dll"), b"proxy").fixture("write fixture");
        let state = crate::prelude::state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

        let plan = collect_bootstrap_plan(&root, "p").fixture("plan");
        assert_eq!(
            plan.files.len(),
            SAMPLE_FILE_COUNT,
            "the bootstrap root contributes both files and the executable"
        );
        let installed = plan
            .files
            .iter()
            .find(|file| file.destination == "d3d9.dll")
            .fixture("d3d9");
        assert!(installed.exists && installed.identical);
        let script = plan
            .files
            .iter()
            .find(|file| file.destination == "script.cs")
            .fixture("script");
        assert!(!script.exists);
        let executable = plan
            .files
            .iter()
            .find(|file| file.destination == "gta_sa.exe")
            .fixture("executable");
        assert!(
            !executable.installable,
            "bootstrap-install never replaces the game executable"
        );
        assert!(
            executable.reason.contains("game executable"),
            "the report says what the file is: {}",
            executable.reason
        );
        assert_eq!(plan.present, SAMPLE_PRESENT);
        assert_eq!(plan.identical, 1);
        assert_eq!(plan.missing, 1);
        // Windows can report DirectoryNotEmpty while a just-written fixture or
        // its hash-cache entry is still being finalized.
        let mut removed = false;
        for _ in 0..WAIT_ATTEMPTS
        {
            if fs::remove_dir_all(&root).is_ok()
            {
                removed = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(removed, "test fixture directory could not be removed");
    }

    #[test]
    fn a_loader_proxy_is_planned_at_the_game_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-proxy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("source");
        fs::create_dir_all(source.join("-Main")).fixture("create fixture");
        fs::write(source.join("-Main").join("d3d9.dll"), b"proxy").fixture("write fixture");
        fs::write(source.join("-Main").join("enbseries.ini"), b"enable=1").fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let state = crate::prelude::state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"-Main","target":"modloader/100_ethmods","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

        let plan = collect_bootstrap_plan(&root, "p").fixture("plan");
        assert_eq!(plan.files.len(), 1, "only the proxy DLL is runtime content");
        let file = plan.files.first().expect("the proxy DLL");
        assert_eq!(
            file.destination, "d3d9.dll",
            "the loader searches beside the executable, never inside modloader"
        );
        assert!(file.reason.contains("game root"));
        assert!(!file.exists);
        assert_eq!(plan.missing, 1);
        let mut removed = false;
        for _ in 0..WAIT_ATTEMPTS
        {
            if fs::remove_dir_all(&root).is_ok()
            {
                removed = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(removed, "test fixture directory could not be removed");
    }

    #[test]
    fn a_proxy_two_roots_reach_is_planned_once()
    {
        // A release folder installs whole, and the plan adds the loader proxy
        // inside it as its own bootstrap root. Both roots reached the one
        // file, so bootstrap-plan listed and counted it twice.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-twice-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("source");
        fs::create_dir_all(source.join("MyPlugin v1.0")).fixture("create fixture");
        fs::write(source.join("MyPlugin v1.0").join("dinput8.dll"), b"proxy").fixture("write fixture");
        fs::write(source.join("MyPlugin v1.0").join("MyPlugin.asi"), b"plugin").fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let state = crate::prelude::state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"MyPlugin v1.0","target":".","kind":"asi","enabled":true,"optional":false}},{{"source":"MyPlugin v1.0/dinput8.dll","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

        let plan = collect_bootstrap_plan(&root, "p").fixture("plan");
        assert_eq!(plan.files.len(), 1, "the proxy is one file: {:?}", plan.files);
        assert_eq!(plan.missing, 1);
        let mut removed = false;
        for _ in 0..WAIT_ATTEMPTS
        {
            if fs::remove_dir_all(&root).is_ok()
            {
                removed = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(removed, "test fixture directory could not be removed");
    }
}
