fn profile_for_instance(instance: &SteamInstanceNames, profiles: &[String]) -> Option<String>
{
    let mut candidates = Vec::new();
    if let Some(name) = &instance.manifest_name
    {
        candidates.push(name.clone());
    }
    if let Some(folder) = &instance.common_folder
    {
        candidates.push(folder.clone());
    }
    return profiles
        .iter()
        .find(|profile| {
            candidates
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(profile))
        })
        .cloned();
}

fn normalize_path_text(value: &str) -> String
{
    return value.replace('\\', "/").to_ascii_lowercase();
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn blacklist_entries_match_escaped_paths_and_profiles_are_found()
    {
        let special_k = fixture_root("status");
        fs::create_dir_all(special_k.join("Global")).fixture("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Probe Game"))
            .fixture("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Probe Game\n; comment\n\n",
        )
        .fixture("write blacklist");
        fs::write(special_k.join("Global").join("whitelist.ini"), "")
            .fixture("write whitelist");

        let game_root = special_k
            .join("Library")
            .join("steamapps")
            .join("common")
            .join("Probe Game")
            .join("nested");
        fs::create_dir_all(&game_root).fixture("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).fixture("status");
        assert_eq!(status.blacklist_entries, 1);
        assert_eq!(status.whitelist_entries, 0);
        let instance = &status.instances[0];
        assert_eq!(instance.profile.as_deref(), Some("Probe Game"));
        assert_eq!(instance.blacklist_matches, vec!["common\\\\Probe Game".to_string()]);
        assert!(special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    #[test]
    fn an_unrelated_game_has_no_matches_or_profile()
    {
        let special_k = fixture_root("unrelated");
        fs::create_dir_all(special_k.join("Global")).fixture("create fixture");
        fs::create_dir_all(special_k.join("Profiles").join("Other Game"))
            .fixture("create profile");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Other Game\n",
        )
        .fixture("write blacklist");
        let game_root = special_k.join("Library").join("Probe Game");
        fs::create_dir_all(&game_root).fixture("create game root");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: game_root,
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let status = collect_special_k_status(&special_k, &instances).fixture("status");
        let instance = &status.instances[0];
        assert!(instance.blacklist_matches.is_empty());
        assert!(instance.profile.is_none());
        assert!(!special_k_status_line(instance).contains("BLACKLISTED"));
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    #[test]
    fn game_logs_are_inventoried_with_a_crash_tail()
    {
        let special_k = fixture_root("logs");
        fs::create_dir_all(special_k.join("Profiles").join("Probe Game").join("logs"))
            .fixture("create fixture");
        fs::write(
            special_k.join("Profiles").join("Probe Game").join("logs").join("SpecialK.log"),
            "info\n",
        )
        .fixture("write log");
        fs::write(
            special_k.join("Profiles").join("Probe Game").join("logs").join("crash.log"),
            "first line\n\nException caught\nGame crashed\n",
        )
        .fixture("write crash log");
        let instances = vec![SteamInstanceNames {
            instance_id: "probe".to_string(),
            root: special_k.join("Library").join("Probe Game"),
            manifest_name: Some("Probe Game".to_string()),
            common_folder: Some("Probe Game".to_string()),
        }];
        let games = collect_special_k_logs(&special_k, &instances).fixture("logs");
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].files.len(), SAMPLE_FILE_COUNT);
        assert_eq!(
            games[0].crash_tail,
            vec!["first line".to_string(), "Exception caught".to_string(), "Game crashed".to_string()]
        );
        fs::remove_dir_all(&special_k).fixture("remove fixture");
    }

    fn fixture_root(name: &str) -> PathBuf
    {
        return env::temp_dir().join(format!(
            "sa-mod-manager-special-k-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
    }
}
