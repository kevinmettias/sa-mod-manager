// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// One presence check for the GTA SA runtime layer, shared by the `game`
/// command, the doctor and the UI status panel so the checklist cannot drift.
#[derive(Clone, Debug)]
pub(crate) struct InfrastructureItem
{
    pub(crate) label: String,
    pub(crate) relative: String,
    pub(crate) present: bool,
}

struct InfrastructureCheck
{
    label: &'static str,
    relative: &'static str,
}

/// The checklist label of the ASI loader item.
pub(crate) const ASI_LOADER_LABEL: &str = "ASI loader DLL";

/// The file Silent's ASI loader installs, under which the loader is reported
/// when none is installed.
pub(crate) const SILENT_ASI_LOADER_FILE: &str = "vorbisFile.dll";

/// Files whose presence shows an ASI loader is installed. Silent's ASI loader
/// replaces vorbisFile.dll and keeps the game's own library as
/// vorbisHooked.dll; the Ultimate ASI Loader goes by one of these proxy names.
/// vorbisFile.dll itself is in every install and proves nothing.
pub(crate) const ASI_LOADER_MARKERS: [&str; 9] = [
    "vorbisHooked.dll",
    "dinput8.dll",
    "dsound.dll",
    "version.dll",
    "winmm.dll",
    "ddraw.dll",
    "d3d8.dll",
    "d3d9.dll",
    "msacm32.dll",
];

const BUILTIN_CHECKS: [InfrastructureCheck; 6] = [
    InfrastructureCheck {
        label: "Steam executable",
        relative: "gta-sa.exe",
    },
    InfrastructureCheck {
        label: "Classic executable",
        relative: "gta_sa.exe",
    },
    InfrastructureCheck {
        label: "Mod Loader ASI",
        relative: "modloader.asi",
    },
    InfrastructureCheck {
        label: "Mod Loader folder",
        relative: "modloader",
    },
    InfrastructureCheck {
        label: "CLEO ASI",
        relative: "CLEO.asi",
    },
    InfrastructureCheck {
        label: "CLEO folder",
        relative: "CLEO",
    },
];

/// The built-in runtime checklist plus any user-configured extra checks.
pub(crate) fn inspect_infrastructure(game_root: &Path) -> Vec<InfrastructureItem>
{
    let mut items: Vec<InfrastructureItem> = BUILTIN_CHECKS
        .iter()
        .map(|check| infrastructure_item(game_root, check.label, check.relative))
        .collect();
    let loader = installed_asi_loader(game_root);
    items.push(InfrastructureItem {
        label: ASI_LOADER_LABEL.to_string(),
        relative: loader.unwrap_or(SILENT_ASI_LOADER_FILE).to_string(),
        present: loader.is_some(),
    });
    for (label, relative) in crate::settings::extra_infrastructure_checks()
    {
        let infrastructure_item_value = infrastructure_item(game_root, label, relative);
        items.push(infrastructure_item_value);
    }
    return items;
}

fn infrastructure_item(
    game_root: &Path,
    label: &str,
    relative: &str,
) -> InfrastructureItem
{
    return InfrastructureItem {
        label: label.to_string(),
        relative: relative.to_string(),
        present: game_root.join(relative).exists(),
    };
}

/// The files an imported package can provide a checklist item with: its own,
/// and for the ASI loader the files a loader package ships (Silent's loader
/// keeps the game's library as vorbisHooked.dll; the Ultimate ASI Loader is
/// usually dinput8.dll).
pub(crate) fn infrastructure_provider_files(item: &InfrastructureItem) -> Vec<&str>
{
    let mut files = vec![item.relative.as_str()];
    if item.label == ASI_LOADER_LABEL
    {
        files.extend(["vorbisHooked.dll", "dinput8.dll"]);
    }
    return files;
}

/// Why the runtime layer needs a checklist item that is missing.
pub(crate) fn infrastructure_requirement(item: &InfrastructureItem) -> String
{
    if item.label == ASI_LOADER_LABEL
    {
        return "An ASI loader is required by the runtime layer (vorbisFile.dll keeping the game's own as vorbisHooked.dll, or dinput8.dll); without one no .asi loads.".to_string();
    }
    return format!("{} is required by the runtime layer.", item.relative);
}

/// The ASI loader file in the game folder, if one is installed.
pub(crate) fn installed_asi_loader(game_root: &Path) -> Option<&'static str>
{
    return ASI_LOADER_MARKERS.iter().copied().find(|name| game_root.join(name).is_file());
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
                .any(|item| item.label == ASI_LOADER_LABEL && item.present);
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
