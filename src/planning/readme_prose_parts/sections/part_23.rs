    #[test]
    fn a_link_keeps_none_of_the_sentence_around_it()
    {
        // The end of a link was trimmed only until a character a URL may hold,
        // and `.` is one: "(see https://…/mods/45?tab=files)." kept `).`, and a
        // repository linked at the end of a sentence was named `repo.`. The
        // update source stored that text as the mod's page.
        for (line, url) in a_link_keeps_none_of_the_sentence_around_it_cases()
        {
            assert_eq!(external_download_url(line, None).as_deref(), Some(url), "{line}");
        }
    }

    /// Cases for `a_link_keeps_none_of_the_sentence_around_it`, declared apart from the logic that reads them.
    fn a_link_keeps_none_of_the_sentence_around_it_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![
            (
                "Download updates (https://www.nexusmods.com/gtasanandreas/mods/45?tab=files).",
                "https://www.nexusmods.com/gtasanandreas/mods/45?tab=files",
            ),
            ("Source code: https://github.com/owner/mymod.", "https://github.com/owner/mymod"),
            ("Get it from https://example.com/file.zip!", "https://example.com/file.zip"),
            ("Is it at https://example.com/page?", "https://example.com/page"),
            ("<https://example.com/x>", "https://example.com/x"),
            ("See https://en.wikipedia.org/wiki/Mod_(video_games) for more", "https://en.wikipedia.org/wiki/Mod_(video_games)"),
            ("see https://openiv.com/ for details.", "https://openiv.com/"),
        ];
    }
