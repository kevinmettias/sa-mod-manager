
fn target_order(kind: &TargetKind) -> u8
{
    return match kind
    {
        TargetKind::Bootstrap => 0,
        TargetKind::ModLoader => 1,
        // CLEO scripts, then their modules/plugins/text/saves on top, before ASI.
        TargetKind::Cleo => TARGET_ORDER_CLEO,
        TargetKind::CleoModules => TARGET_ORDER_CLEO_MODULES,
        TargetKind::CleoPlugin => TARGET_ORDER_CLEO_PLUGIN,
        TargetKind::CleoText => TARGET_ORDER_CLEO_TEXT,
        TargetKind::CleoSaves => TARGET_ORDER_CLEO_SAVES,
        TargetKind::Scripts => TARGET_ORDER_SCRIPTS,
        TargetKind::Asi => TARGET_ORDER_ASI,
        TargetKind::DirectManaged => TARGET_ORDER_DIRECT_MANAGED,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test] // literal: allow test fixture value is the specimen under judgment
    fn cleo_components_route_to_their_own_folders()
    {
        // literal: allow test fixture value is the specimen under judgment
        let game = Path::new("/game"); // literal: allow test fixture value is the specimen under judgment
        let cases = [
            // literal: allow test fixture value is the specimen under judgment
            (Component::Cleo, game.join("CLEO")), // literal: allow test fixture value is the specimen under judgment
            (Component::CleoText, game.join("CLEO").join("cleo_text")),
            (
                Component::CleoPlugin,
                game.join("CLEO").join("cleo_plugins"), // literal: allow test fixture value is the specimen under judgment
            ), // literal: allow test fixture value is the specimen under judgment
            (
                // literal: allow test fixture value is the specimen under judgment
                Component::CleoModules,
                game.join("CLEO").join("cleo_modules"), // literal: allow test fixture value is the specimen under judgment
            ),
            (Component::CleoSaves, game.join("CLEO").join("cleo_saves")),
        ];
        for (component, expected) in cases
        {
            let kind = target_kind(&candidate_with(component));
            assert_eq!(target_root_for(&kind, game, "pkg"), expected);
        }
    }

    #[test]
    fn wrapper_shape_strips_the_single_top_folder()
    {
        let entries = vec![
            PackageEntry {
                path: "SomeMod/CLEO/a.cs".to_string(),
                size: 1,
                is_dir: false,
            },
            PackageEntry {
                path: "SomeMod/CLEO/b.cs".to_string(),
                size: 2,
                is_dir: false,
            },
        ];
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &entries),
            "SomeMod"
        );
        // A non-wrapper shape or an explicit inner source is left unchanged.
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::Mixed), &entries),
            "."
        );
        assert_eq!(
            wrapper_stripped_source("SomeMod".to_string(), Some(PackageShape::WrapperFolder), &entries),
            "SomeMod"
        );
        // A package-root file means there is no single wrapper to strip.
        let mut with_root_file = entries;
        with_root_file.push(PackageEntry {
            path: "loose.txt".to_string(),
            size: 1,
            is_dir: false,
        });
        assert_eq!(
            wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &with_root_file),
            "."
        );
    }

    #[test]
    fn gta_iv_targets_route_plugins_scripts_and_overlays()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-iv-targets-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
        let game = root.clone();

        assert_eq!(target_root_for(&TargetKind::Asi, &game, "pkg"), game.join("plugins"));
        assert_eq!(target_root_for(&TargetKind::Cleo, &game, "pkg"), game.join("scripts"));
        assert_eq!(target_root_for(&TargetKind::Scripts, &game, "pkg"), game.join("scripts"));
        assert_eq!(target_root_for(&TargetKind::Bootstrap, &game, "pkg"), game);
        assert_eq!(
            gta_iv_overlay_target(&game, "update/pc"),
            Some(game.join("update").join("pc"))
        );
        assert_eq!(
            gta_iv_overlay_target(&game, "update"),
            Some(game.join("update"))
        );
        assert_eq!(gta_iv_overlay_target(&game, "plugins"), Some(game.join("plugins")));
        assert_eq!(gta_iv_overlay_target(&game, "docs"), None);

        // ScriptHookDotNet scripts are classified as script-folder content.
        let mut components = BTreeSet::new();
        classify_component("MyScript.net.dll", &mut components);
        assert!(components.contains(&Component::Scripts));

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    fn candidate_with(component: Component) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: "pkg".to_string(),
            target_strategy: "CLEO".to_string(),
            file_count: 1,
            total_bytes: 1,
            component_paths: BTreeSet::from([component]),
            notes: BTreeSet::new(),
        };
    }

    #[test]
    fn source_stats_index_matches_exact_and_prefix_but_not_lookalikes()
    {
        let index = index_of(&[
            ("data", TEST_ARCHIVE_BYTES),
            ("data.bak", TEST_LOOKALIKE_BYTES), // lookalike: sorts between "data" and "data/" but must not match
            ("data/handling.cfg", TEST_HANDLING_BYTES),
            ("data/anim/x", TEST_ANIM_BYTES),
            ("models/left.dff", TEST_MODEL_BYTES),
        ]);

        // exact ("data") + everything under "data/", excluding "data.bak"
        assert_eq!(
            index.stats("data"),
            SourceStats { file_count: EXPECTED_ARCHIVE_ENTRY_COUNT, total_bytes: EXPECTED_ARCHIVE_BYTES }
        );
        assert_eq!(index.stats("data/anim"), SourceStats { file_count: 1, total_bytes: TEST_ANIM_BYTES });
        assert_eq!(index.stats("models"), SourceStats { file_count: 1, total_bytes: TEST_MODEL_BYTES });
        assert_eq!(index.stats("missing"), SourceStats { file_count: 0, total_bytes: 0 });
        assert_eq!(
            index.stats("."),
            SourceStats { file_count: EXPECTED_ROOT_ENTRY_COUNT, total_bytes: EXPECTED_ROOT_BYTES }
        );
    }

    fn index_of(paths: &[(&str, u64)]) -> SourceStatsIndex
    {
        let mut entries: Vec<(String, u64)> = paths
            .iter()
            .map(|(path, size)| (normalize_path(path), *size))
            .collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let total = SourceStats { file_count: entries.len(), total_bytes: entries.iter().map(|(_, size)| size).sum() };
        return SourceStatsIndex { entries, total };
    }
}
