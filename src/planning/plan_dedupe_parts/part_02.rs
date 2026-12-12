#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{PathBuf, env, fs, unix_now};

    #[test]
    fn shared_relative_paths_are_the_overlap()
    {
        let first: BTreeSet<String> = [
            "models/txd/loadscs.txd".to_string(),
            "readme.txt".to_string(),
        ]
        .into();
        let second: BTreeSet<String> =
            ["models/txd/loadscs.txd".to_string()].into();
        assert_eq!(
            shared_relative_paths(&first, &second),
            vec!["models/txd/loadscs.txd"]
        );
    }

    #[test]
    fn the_collision_message_names_both_options_and_the_shared_file()
    {
        let collision = OptionCollision {
            first: "Loadscreens 2K Definitive".to_string(),
            second: "Loadscreens 4K Definitive".to_string(),
            target: "f:/game/modloader/100".to_string(),
            shared: vec!["models/txd/loadscs.txd".to_string()],
        };
        let message = option_collision_message(&collision);
        assert!(message.contains("`Loadscreens 2K Definitive`"), "{message}");
        assert!(message.contains("`Loadscreens 4K Definitive`"), "{message}");
        assert!(message.contains("loadscs.txd"), "{message}");
        assert!(message.contains("only one variant can be active"), "{message}");
    }

    #[test]
    fn a_broader_folder_operation_drops_an_identically_placed_child()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-folders-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("update").join("common").join("data"))
            .fixture("create package");
        fs::write(package.join("update").join("common").join("data").join("x.dat"), b"x")
            .fixture("write payload");
        fs::create_dir_all(package.join("update").join("pc").join("data"))
            .fixture("create package");
        fs::write(package.join("update").join("pc").join("data").join("y.dat"), b"y")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("update", game.join("update")),
            test_operation("update/common", game.join("update").join("common")),
            test_operation("update/pc", game.join("update").join("pc")),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(
            operations.len(),
            1,
            "the broader `update` root already places the children: {:?}",
            operations.iter().map(|op| &op.source_root).collect::<Vec<_>>()
        );
        assert_eq!(operations[0].source_root, "update");

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_operation_covers_file_operations_it_places_at_the_same_destination()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-files-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("WrapperVersion")).fixture("create package");
        fs::write(package.join("WrapperVersion").join("enbbloom.fx"), b"shader")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("WrapperVersion", game.clone()),
            test_operation("WrapperVersion/enbbloom.fx", game.clone()),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(operations.len(), 1);
        assert_eq!(operations[0].source_root, "WrapperVersion");

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_different_destination_is_not_covered()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-target-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("WrapperVersion")).fixture("create package");
        fs::write(package.join("WrapperVersion").join("enbbloom.fx"), b"shader")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("WrapperVersion", game.clone()),
            test_operation("WrapperVersion/enbbloom.fx", game.join("enbseries")),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(
            operations.len(),
            SAMPLE_COUNT,
            "the file lands somewhere the folder does not"
        );

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_operation(source: &str, target: PathBuf) -> InstallOperation
    {
        return InstallOperation {
            source_root: source.to_string(),
            target_kind: TargetKind::DirectManaged,
            target_root: target,
            file_count: 1,
            total_bytes: 1,
            notes: Vec::new(),
            optional: false,
        };
    }
}
