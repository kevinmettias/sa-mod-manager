#[cfg(test)]
mod moved_game_tests
{
    use super::*;

    #[test]
    fn a_batch_restores_into_the_game_folder_it_was_moved_to()
    {
        // A trash manifest records each entry by its absolute path. Once the
        // game folder was moved or renamed that path named the old place, and
        // restoring was refused as escaping the game root.
        let fixture = env::temp_dir().join(format!(
            "sa-mod-manager-trash-moved-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let before = fixture.join("Before");
        let profile = state_directory(&before).join("profiles").join("Main.json");
        fs::create_dir_all(profile.parent().fixture("profiles folder")).fixture("create fixture");
        fs::write(&profile, b"{}").fixture("write profile");
        let batch = move_paths_to_trash(&before, "profiles", std::slice::from_ref(&profile))
            .fixture("trash move")
            .fixture("a batch exists");
        let batch_name = batch.file_name().and_then(OsStr::to_str).fixture("batch name").to_string();
        let after = fixture.join("After");
        fs::rename(&before, &after).fixture("move the game folder");

        let restored = restore_trash(&after, &batch_name, ForceMode::Unforced).fixture("restore after the move");

        assert_eq!(restored, 1);
        assert!(state_directory(&after).join("profiles").join("Main.json").is_file());
        assert!(!before.exists(), "nothing is written to the old place");
        fs::remove_dir_all(&fixture).fixture("remove fixture");
    }
}
