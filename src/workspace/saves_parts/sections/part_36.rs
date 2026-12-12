    #[test]
    fn a_documents_folder_moved_off_the_profile_is_searched_for_saves()
    {
        // Windows lets the owner move Documents anywhere (its Location tab,
        // folder redirection), and the game keeps its saves under the folder
        // Windows reports. Only the profile's own Documents and OneDrive's
        // were searched, so a moved Documents' saves were never found: no
        // snapshot was taken before a run, and a managed session could not
        // start.
        let moved = PathBuf::from("D:\\Moved\\Documents");
        let profile = PathBuf::from("C:\\Users\\owner");
        let homes = DocumentHomes {
            known: Some(moved.clone()),
            user_profile: Some(profile.clone()),
            onedrive: Vec::new(),
        };

        let candidates = save_root_candidates_from(Some(GameAdapterId::GtaSa), &homes);

        let moved_saves = moved.join("GTA San Andreas User Files");
        let profile_saves = profile.join("Documents").join("GTA San Andreas User Files");
        let position = |wanted: &PathBuf| candidates.iter().position(|path| path == wanted);
        assert!(position(&moved_saves).is_some(), "{candidates:?}");
        assert!(
            position(&moved_saves) < position(&profile_saves),
            "the folder Windows reports comes first: {candidates:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_reports_the_users_documents_folder()
    {
        let known = known_documents_folder();
        assert!(known.as_ref().is_some_and(|path| path.is_absolute()), "{known:?}");
        assert!(DocumentHomes::current().documents().first() == known.as_ref());
    }
