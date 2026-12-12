#[cfg(test)]
mod positional_game_root_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_game_folder_given_without_the_flag_is_resolved_like_one_given_with_it()
    {
        // `recover`, `init`, `profiles`, `game` and `logs` take the game folder
        // with or without `--game`, but only a `--game` value was resolved to
        // the install's own root. Typed bare, `"F:\Games\GTA SA\"` arrived as
        // `F:\Games\GTA SA"`, and `recover` reported nothing to recover in a
        // folder that does not exist.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-positional-game-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let typed = format!("{}\"", root.display());

        assert_eq!(optional_game_root_from_raw_arguments(vec![typed]), root);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
