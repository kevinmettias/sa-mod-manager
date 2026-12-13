
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the update source under judgment is what these name.
    const SAMPLE_NEXUS_ID: u64 = 11153;
    const SAMPLE_EMBEDDED_ID: u64 = 233008;
    const SAMPLE_SMALL_ID: u64 = 2952;
    const SAMPLE_STORED_ID: u64 = 2222;

    #[test]
    fn classifies_nexus_and_github_urls()
    {
        let nexus = nexus_source("https://www.nexusmods.com/gtasanandreas/mods/11153?tab=files")
            .fixture("nexus");
        assert_eq!(nexus.kind, "nexus");
        assert_eq!(nexus.nexus_game.as_deref(), Some("gtasanandreas"));
        assert_eq!(nexus.nexus_mod_id, Some(SAMPLE_NEXUS_ID));
        assert!(!nexus.confirmed);

        let github = github_source("https://github.com/BurntSushi/ripgrep/releases/tag/14.1.1")
            .fixture("github");
        assert_eq!(github.kind, "github");
        assert_eq!(github.github_owner.as_deref(), Some("burntsushi"));
        assert_eq!(github.github_repo.as_deref(), Some("ripgrep"));
        assert_eq!(
            github.page_url.as_deref(),
            Some("https://github.com/burntsushi/ripgrep")
        );

        assert!(github_source("https://github.com/topics/rust").is_none());
        assert!(nexus_source("http://www.nexusmods.com/gtasanandreas/mods/1").is_none());
    }

    #[test]
    fn filters_credit_lines_and_unrelated_repositories()
    {
        assert!(is_credit_or_dependency_line(
            "This mod uses TinyMPL: https://github.com/sbabbi/tinympl"
        ));
        assert!(!is_credit_or_dependency_line(
            "Download: https://github.com/owner/mymod"
        ));
        let mut tokens = BTreeSet::new();
        tokens.insert("earshot".to_string());
        assert!(is_github_mod_match(
            &tokens,
            "theartemmaps1",
            "earshotopenal"
        ));
        assert!(!is_github_mod_match(&tokens, "sbabbi", "tinympl"));
        assert_eq!(
            embedded_nexus_id("233008-prop-vehicles-project-gtasa_manual"),
            Some(SAMPLE_EMBEDDED_ID)
        );
        assert_eq!(
            embedded_nexus_id("storyline_improvement-2952-v1-1766614258"),
            Some(SAMPLE_SMALL_ID)
        );
        assert_eq!(embedded_nexus_id("1527714240_sa_directx_2.0-final"), None);
        assert_eq!(embedded_nexus_id("mod-2024-release"), None);
        assert_eq!(embedded_nexus_id("enbseries_gtasa_v0430"), None);
    }

    #[test]
    fn detects_a_readme_link_and_writes_it_unconfirmed()
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-detect-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let source = root.join("library-source");
        std::fs::create_dir_all(&source).fixture("create source");
        std::fs::write(
            source.join("readme.txt"),
            "Download the latest version from https://www.nexusmods.com/gtasanandreas/mods/2222\n",
        )
        .fixture("write readme");
        let mods = state_directory(&root).join("mods").join("m");
        std::fs::create_dir_all(&mods).fixture("create mod");
        std::fs::write(
            mods.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"source_root":{}}}"#,
                serde_json::to_string(&source).fixture("path")
            ),
        )
        .fixture("write config");

        let report = detect_update_sources(&root, Some("m"), DryRun::Apply).fixture("detect");
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].source.kind, "nexus");
        assert!(!report.candidates[0].source.confirmed);
        assert_eq!(report.written, vec!["m".to_string()]);

        let stored = read_mod_config_json(&mods.join("mod.json")).fixture("read");
        let stored_source = stored.update_source.fixture("stored source");
        assert_eq!(stored_source.kind, "nexus");
        assert!(!stored_source.confirmed);
        assert_eq!(stored_source.nexus_mod_id, Some(SAMPLE_STORED_ID));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
