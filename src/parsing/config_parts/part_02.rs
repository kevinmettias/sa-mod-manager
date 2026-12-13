
#[cfg(test)]
mod tests
{
    use super::*;

    struct TemporaryProfile<'a>
    {
        name: &'a str,
        contents: &'a str,
    }

    #[test]
    fn rejects_profile_with_future_format_version()
    {
        let path = temporary_profile(TemporaryProfile {
            name: "future",
            contents: "{\"version\": 99, \"name\": \"future\", \"mods\": []}",
        });
        let err = read_profile_json(&path).unwrap_err().to_string();
        assert!(err.contains("newer than this manager supports"), "{err}");
        fs::remove_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn honors_explicit_game_root_and_preserves_unknown_fields()
    {
        // An explicit game_root overrides the location-derived one, and a mod
        // entry with no config path resolves under it.
        let path = temporary_profile(TemporaryProfile {
            name: "portable",
            contents: "{\"name\": \"portable\", \"game_root\": \"Z:/Custom Install\", \"custom_note\": \"keep me\", \"mods\": [{\"id\": \"cleo\"}]}",
        });
        let profile = read_profile_json(&path)
            .fixture("the test fixture is created before this assertion reads it");
        // The mod config resolves under the explicit game root (the `Z:/…` prefix
        // is preserved verbatim in the joined path root).
        assert!(
            profile.mods[0]
                .config
                .to_string_lossy()
                .starts_with("Z:/Custom Install"),
            "config was {}",
            profile.mods[0].config.display()
        );
        // The unmodeled top-level field is preserved.
        assert_eq!(
            profile
                .extra
                .get("custom_note")
                .and_then(serde_json::Value::as_str),
            Some("keep me")
        );
        fs::remove_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn mod_config_rejects_newer_versions_and_normalizes_shape_review()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modcfg-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("mod.json");
        fs::write(
            &path,
            r#"{"version":2,"id":"m","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let err = match read_mod_config_json(&path)
        {
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            Ok(_) => panic!("newer version must be refused"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("format version 2"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"cleo-package","review":"approved","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&path).fixture("read config");
        assert_eq!(config.shape.as_deref(), Some("cleo-package"));
        assert_eq!(config.review.as_deref(), Some("approved"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"future-shape","review":"maybe","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&path).fixture("read config");
        assert!(config.shape.is_none(), "unknown shape is not trusted");
        assert_eq!(config.review.as_deref(), Some("needs-review"), "unknown review is not trusted");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn reads_available_options_and_notes_from_mod_config()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modconfig-options-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let dir = root.join("mods").join("m");
        fs::create_dir_all(&dir).fixture("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","available_options":["1 - High","2 - Medium"],"notes":["readme option-set 78%"]}"#,
        )
        .fixture("write fixture");
        let config =
            read_mod_config_json(&dir.join("mod.json")).fixture("read mod config");
        assert_eq!(config.available_options, vec!["1 - High", "2 - Medium"]);
        assert_eq!(config.notes, vec!["readme option-set 78%"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn reads_the_stored_option_selection()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modconfig-includes-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let dir = root.join("mods").join("m");
        fs::create_dir_all(&dir).fixture("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","included_options":["en","Optionals/HD"]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&dir.join("mod.json")).fixture("read mod config");
        assert_eq!(config.included_options, vec!["en", "Optionals/HD"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_with_an_unreadable_review_state_stays_held_for_review()
    {
        // The review gate holds a risky package until the user approves it.
        // A review state the manager cannot read (`needs reveiw`, typed into
        // mod.json by hand) was dropped as no state at all, which a run deploys
        // as if approved: the gate opened on a typo. Unread, it now holds.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modcfg-review-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("mod.json");
        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"direct-game-tree","review":"needs reveiw","install_roots":[]}"#,
        )
        .fixture("write fixture");

        let config = read_mod_config_json(&path).fixture("read config");

        assert!(!crate::planning::is_mod_config_deployable(&config), "the package is still held for review");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn temporary_profile(profile: TemporaryProfile<'_>) -> PathBuf
    {
        let name = profile.name;
        let contents = profile.contents;
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-cfg-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = root
            .join(".sa-mod-manager")
            .join("profiles")
            .join(format!("{name}.json"));
        fs::create_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
        fs::write(&path, contents)
            .fixture("the test fixture is created before this assertion reads it");
        return path;
    }

}
