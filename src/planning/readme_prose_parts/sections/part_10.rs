
    #[test]
    fn external_download_links_are_found()
    {
        assert_eq!(
            external_download_url(
                "install it in gta5 / mods / update",
                Some("https://example.com/gameconfig")
            )
            .as_deref(),
            Some("https://example.com/gameconfig")
        );
        assert_eq!(
            external_download_url("see https://openiv.com/ for details.", None).as_deref(),
            Some("https://openiv.com/")
        );
        assert_eq!(
            external_download_url("copy the update folder to the game root", None),
            None
        );
    }
