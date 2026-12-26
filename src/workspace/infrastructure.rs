// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// One presence check for the package-declared runtime layer, shared by the
/// `game` command, the doctor and the UI status panel so the checklist cannot
/// drift.
#[derive(Clone, Debug)]
pub(crate) struct InfrastructureItem
{
    pub(crate) label: String,
    pub(crate) relative: String,
    pub(crate) present: bool,
    pub(crate) is_game_executable: bool,
    pub(crate) is_loader: bool,
    pub(crate) provider_files: Vec<String>,
    pub(crate) requirement: Option<String>,
    pub(crate) from_settings: bool,
    pub(crate) missing_severity: Option<String>,
    pub(crate) missing_title: Option<String>,
    /// The runtime kind this item stands for, when the package declares the
    /// runtime but no check of its own for the library file.
    pub(crate) runtime_kind: Option<String>,
}

fn infrastructure_item(
    game_root: &Path,
    executable_names: &[String],
    label: &str,
    relative: &str,
) -> InfrastructureItem
{
    let executable = relative
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|name| {
            executable_names
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
        });
    return InfrastructureItem {
        label: label.to_string(),
        relative: relative.to_string(),
        present: game_root.join(relative).exists(),
        is_game_executable: executable,
        is_loader: false,
        provider_files: Vec::new(),
        requirement: None,
        from_settings: false,
        missing_severity: None,
        missing_title: None,
        runtime_kind: None,
    };
}

/// The checklist entry of a declared runtime: whether its library file is in
/// one of the folders the game's loader searches.
fn runtime_item(
    game_root: &Path,
    spec: &crate::capabilities::package_store::InfrastructureSpec,
    runtime: &crate::capabilities::package_store::InfrastructureRuntimeSpec,
) -> InfrastructureItem
{
    let installed = runtime_library_folders(spec)
        .into_iter()
        .map(|folder| if folder.is_empty() { runtime.asi.clone() } else { format!("{folder}/{}", runtime.asi) })
        .find(|relative| game_root.join(relative).is_file());
    return InfrastructureItem {
        label: runtime.name.clone(),
        present: installed.is_some(),
        relative: installed.unwrap_or_else(|| runtime.asi.clone()),
        is_game_executable: false,
        is_loader: false,
        provider_files: Vec::new(),
        requirement: Some(format!(
            "Mods in {}/ load only with {} ({}).",
            runtime.folder, runtime.name, runtime.asi
        )),
        from_settings: false,
        missing_severity: runtime.missing_severity.map(|severity| severity.id().to_string()),
        missing_title: None,
        runtime_kind: Some(runtime.kind.id().to_string()),
    };
}

/// The folders a runtime's library file can load from: those the package's
/// loader searches, or the game folder when the package declares no loader.
pub(crate) fn runtime_library_folders(
    spec: &crate::capabilities::package_store::InfrastructureSpec,
) -> Vec<&str>
{
    let searched: Vec<&str> = spec
        .loader
        .iter()
        .flat_map(|loader| loader.search_folders.iter().map(String::as_str))
        .collect();
    return if searched.is_empty() { vec![""] } else { searched };
}

/// The runtime checklist declared by the loaded package plus any
/// user-configured extra checks.
pub(crate) fn inspect_infrastructure(game_root: &Path) -> Vec<InfrastructureItem>
{
    let context = crate::game::GameContext::resolve(game_root);
    let executable_names = context.package_executables();
    let mut items = Vec::new();
    if let Some(spec) = context.infrastructure_spec()
    {
        for check in &spec.checks
        {
            let mut item =
                infrastructure_item(game_root, &executable_names, &check.label, &check.path);
            item.missing_severity = check.missing_severity.map(|severity| severity.id().to_string());
            items.push(item);
        }
        if let Some(loader) = &spec.loader
        {
            let installed = loader
                .markers
                .iter()
                .find(|name| game_root.join(name).is_file());
            let relative = installed.map_or(loader.default_path.as_str(), String::as_str);
            items.push(InfrastructureItem {
                label: loader.label.clone(),
                relative: relative.to_string(),
                present: installed.is_some(),
                is_game_executable: false,
                is_loader: true,
                provider_files: loader.provider_files.clone(),
                requirement: Some(loader.requirement.clone()),
                from_settings: false,
                missing_severity: Some("warning".to_string()),
                missing_title: loader.missing_title.clone(),
                runtime_kind: None,
            });
        }
        for runtime in &spec.runtimes
        {
            let has_own_check = spec
                .checks
                .iter()
                .any(|check| check.path.eq_ignore_ascii_case(&runtime.asi));
            if !has_own_check
            {
                items.push(runtime_item(game_root, spec, runtime));
            }
        }
    }
    for (label, relative) in crate::settings::extra_infrastructure_checks()
    {
        let mut item =
            infrastructure_item(game_root, &executable_names, label, relative);
        item.from_settings = true;
        items.push(item);
    }
    return items;
}

/// The files an imported package can provide a checklist item with: its own,
/// and for the loader the package-declared provider files.
pub(crate) fn infrastructure_provider_files(item: &InfrastructureItem) -> Vec<String>
{
    let mut files = vec![item.relative.clone()];
    files.extend(item.provider_files.iter().cloned());
    return files;
}

/// Why the runtime layer needs a checklist item that is missing.
pub(crate) fn infrastructure_requirement(item: &InfrastructureItem) -> String
{
    if let Some(requirement) = &item.requirement
    {
        return requirement.clone();
    }
    return format!("{} is required by the runtime layer.", item.relative);
}

/// The ASI loader file in the game folder, if the package declares a loader
/// and one of its marker files is installed.
pub(crate) fn installed_asi_loader(game_root: &Path) -> Option<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let loader = context.infrastructure_spec()?.loader.as_ref()?;
    return loader
        .markers
        .iter()
        .find(|name| game_root.join(name).is_file())
        .cloned();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn builtin_checks_cover_the_sa_runtime_and_report_presence()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-infra-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("modloader"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");

        let items = inspect_infrastructure(&root);
        let by_relative = |relative: &str| {
            items
                .iter()
                .find(|item| item.relative == relative)
                .map(|item| item.present)
        };
        assert_eq!(by_relative("gta_sa.exe"), Some(true));
        assert_eq!(by_relative("modloader"), Some(true));
        assert_eq!(by_relative("modloader.asi"), Some(false));
        assert_eq!(by_relative("CLEO"), Some(false));
        let by_relative_item = |relative: &str| {
            items.iter().find(|item| item.relative == relative)
        };
        assert!(
            by_relative_item("gta_sa.exe").is_some_and(|item| item.is_game_executable),
            "the package-declared game executable is identified without matching its display label"
        );
        assert!(
            !by_relative_item("modloader").is_some_and(|item| item.is_game_executable),
            "a loader folder is not the game executable"
        );

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }

    #[test]
    fn the_games_own_vorbis_library_is_no_asi_loader()
    {
        // Every San Andreas install ships vorbisFile.dll, the game's own Ogg
        // Vorbis library. The checklist took its presence for Silent's ASI
        // loader, so an unmodded game, where no .asi (ModLoader and CLEO
        // included) ever loads, reported its ASI loader present.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-infra-loader-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("vorbisFile.dll"), b"ogg").expect("the test fixture is created before this assertion reads it");
        let loader_present = |root: &Path| {
            return inspect_infrastructure(root)
                .iter()
                .any(|item| item.is_loader && item.present);
        };
        assert!(!loader_present(&root), "the game's own vorbisFile.dll loads no .asi");

        // Silent's loader keeps the game's library as vorbisHooked.dll.
        fs::write(root.join("vorbisHooked.dll"), b"ogg").expect("the test fixture is created before this assertion reads it");
        assert!(loader_present(&root), "Silent's ASI loader is recognised");
        fs::remove_file(root.join("vorbisHooked.dll")).expect("remove the hooked library");
        // The Ultimate ASI Loader goes by a proxy DLL's name.
        fs::write(root.join("dinput8.dll"), b"ual").expect("the test fixture is created before this assertion reads it");
        assert!(loader_present(&root), "the Ultimate ASI Loader is recognised");
        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
}
