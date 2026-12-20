//! Tests for resolving a path a readme spells out into a game-relative destination.

use crate::game::GameAdapterId;
use std::path::Path;

#[test]
fn a_path_followed_by_an_em_dash_and_prose_still_resolves()
{
    assert_eq!(
        adapter_relative(
            GameAdapterId::GtaV,
            "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data – and extract the \"dlclist.xml\" in some folder of your choice."
        )
        .as_deref(),
        Some("update/update.rpf/common/data"),
        "the dash and trailing prose are not part of the path"
    );
    assert_eq!(
        adapter_relative(
            GameAdapterId::GtaV,
            "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data — and extract the \"dlclist.xml\" in some folder of your choice.\r"
        )
        .as_deref(),
        Some("update/update.rpf/common/data"),
        "an em dash and a carriage return are not path characters"
    );
}

#[test]
fn the_folder_noun_after_a_readme_path_is_not_part_of_it()
{
    // "Copy to your GTA San Andreas\CLEO folder" planned the copy into a
    // folder named `CLEO folder`: the noun after the path, and any prose
    // after it, stayed in the last segment. Earlier segments keep their
    // spaces.
    let cases = [
        (GameAdapterId::GtaSa, r"Copy IVTrainer.asi to your GTA San Andreas\CLEO folder.", "CLEO"),
        (GameAdapterId::GtaSa, "Copy it into GTA San Andreas/data/maps folder please.", "data/maps"),
        (GameAdapterId::GtaSa, r"Copy it to modloader\MyMod directory.", "modloader/MyMod"),
        (GameAdapterId::GtaSa, "Copy it to the CLEO/cleo_plugins folder.", "CLEO/cleo_plugins"),
        (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\mods\update folders", "mods/update"),
        (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\Main Files", "Main Files"),
    ];
    for (adapter, line, expected) in cases
    {
        assert_eq!(adapter_relative(adapter, line).as_deref(), Some(expected), "{line}");
    }
}

#[test]
fn absolute_readme_paths_map_to_game_relative_targets()
{
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, r"copy to x:\Grand Theft Auto V\update\x64\dlcpacks").as_deref(),
        Some("update/x64/dlcpacks")
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks).").as_deref(),
        Some("update/x64/dlcpacks"),
        "closing punctuation is not part of the path"
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks and copy the files").as_deref(),
        Some("update/x64/dlcpacks"),
        "prose after the path is not part of it"
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, "mods/update/x64/dlcpacks/mycar").as_deref(),
        Some("mods/update/x64/dlcpacks/mycar")
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, r"X:\Grand Theft Auto V\").as_deref(),
        Some("."),
        "a path naming only the game root is the root, not unknown"
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, r"1:Copy update folder to X:\Grand Theft Auto V\").as_deref(),
        Some("."),
        "an overlay word before the game root names the source, not the destination"
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, "This mod is for Grand Theft Auto V.").as_deref(),
        None,
        "a prose mention of the game name is not a destination"
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaIv, "GTAIV/pc/data").as_deref(),
        Some("pc/data")
    );
    assert_eq!(
        adapter_relative(GameAdapterId::GtaSa, r"x:\Games\GTA San Andreas\data\maps").as_deref(),
        Some("data/maps")
    );
    assert_eq!(
        adapter_relative(GameAdapterId::SaintsRow3, "mods/MyMod/file.vpp_pc").as_deref(),
        Some("mods/MyMod/file.vpp_pc")
    );
}

#[test]
fn ordinary_prose_does_not_invent_a_path_target()
{
    assert_eq!(adapter_relative(GameAdapterId::GtaSa, "copy the data folder"), None);
    assert_eq!(
        adapter_relative(GameAdapterId::GtaV, "install the scripts folder manually"),
        None
    );
}

fn adapter_relative(adapter: GameAdapterId, line: &str) -> Option<String>
{
    use crate::capabilities::package_store::{PackageRoots, load_packages};
    use crate::game_strategies::DestinationMap;
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: std::path::PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let package = set.resolved(adapter.as_str()).expect("bundled adapter package");
    let placement = package.placement.as_ref().expect("package placement data");
    let map = DestinationMap::from_spec(placement);
    let root = Path::new("C:/GameRoot");
    return map
        .readme_path_target(root, line)
        .and_then(|path| {
            path.strip_prefix(root)
                .ok()
                .map(|relative| relative.to_path_buf())
        })
        .map(|path| {
            let relative = path
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            if relative.is_empty()
            {
                ".".to_string()
            }
            else
            {
                relative
            }
        });
}
