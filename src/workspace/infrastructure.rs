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

const BUILTIN_CHECKS: [InfrastructureCheck; 7] = [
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
    InfrastructureCheck {
        label: "ASI loader DLL",
        relative: "vorbisFile.dll",
    },
];

/// The built-in runtime checklist plus any user-configured extra checks.
pub(crate) fn inspect_infrastructure(game_root: &Path) -> Vec<InfrastructureItem>
{
    let mut items: Vec<InfrastructureItem> = BUILTIN_CHECKS
        .iter()
        .map(|check| infrastructure_item(game_root, check.label, check.relative))
        .collect();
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
}
