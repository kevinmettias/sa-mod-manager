#[cfg(test)]
mod game_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn the_san_andreas_catalog_is_not_checked_against_another_game()
    {
        // The built-in catalog lists San Andreas runtimes (CLEO+, Open Limit
        // Adjuster, SkyGfx...). `deps` and the compatibility rules checked it
        // against every game, so a GTA V install was told it was missing
        // CLEO+ and RoSA. The UI already shows the catalog for San Andreas
        // only. An entry of the user's own catalog still applies to any game.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deps-other-game-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").fixture("write exe");
        let mut catalog = builtin_dependencies();
        catalog.push(Dependency {
            id: "shvdn".to_string(),
            name: "ScriptHookVDotNet".to_string(),
            files: vec!["ScriptHookVDotNet.asi".to_string()],
            folders: Vec::new(),
            optional: false,
            required_by: Vec::new(),
            url: None,
            sha256: None,
            notes: String::new(),
        });

        let statuses = dependency_status_from(&root, catalog);

        let ids: Vec<&str> = statuses.iter().map(|status| status.id.as_str()).collect();
        assert_eq!(ids, vec!["shvdn"], "only the user's entry applies to GTA V");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
