
#[cfg(test)]
mod asset_conflict_tests
{
    use super::*;

    #[test]
    fn conflicts_group_by_adapter_asset_family()
    {
        let conflicts = vec![
            conflict_report("models/car.txd"),
            conflict_report("models/car.dff"),
            conflict_report("data/handling.cfg"),
        ];
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-asset-families-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let adapter = discover_install_at(&root).map(|install| install.adapter);
        let groups = group_conflicts_by_asset_family(adapter, &conflicts);
        assert_eq!(groups.get("texture").map(Vec::len), Some(1));
        assert_eq!(groups.get("model").map(Vec::len), Some(1));
        assert!(!groups.contains_key("config"));
        assert!(
            group_conflicts_by_asset_family(None, &conflicts).is_empty(),
            "an unknown adapter declares no asset families"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn conflict_report(target: &str) -> ProfileConflict
    {
        return ProfileConflict {
            target: target.to_string(),
            providers: vec!["a".to_string(), "b".to_string()],
            winner: "b".to_string(),
            winner_override: None,
            protected: None,
            documentation: false,
            mergeable: false,
        };
    }
}

#[cfg(test)]
mod shadowed_mod_tests
{
    use super::*;

    #[test]
    fn only_a_mod_that_wins_none_of_its_copyable_targets_is_shadowed()
    {
        let entries = [
            fixture_entry("a.dat", &["old", "new"]),
            fixture_entry("b.dat", &["old", "new"]),
            fixture_entry("unique.dat", &["partial", "new"]),
            fixture_entry("solo.dat", &["partial"]),
            fixture_entry("readme.txt", &["old", "new"]),
        ];
        let shadowed = shadowed_mods(&entries, &BTreeMap::new(), None);
        assert_eq!(shadowed.len(), 1, "only `old` wins nothing: {shadowed:?}");
        assert_eq!(shadowed[0].mod_id, "old");
        assert_eq!(shadowed[0].provided, SAMPLE_FILE_COUNT, "documentation does not count");
        assert_eq!(shadowed[0].winner, "new");
        assert_eq!(shadowed[0].won_by_winner, SAMPLE_FILE_COUNT);
    }

    #[test]
    fn a_mod_with_an_undecided_claim_is_not_called_shadowed()
    {
        let entries = [fixture_entry("a.dat", &["old", "new"])];
        let mut winners = BTreeMap::new();
        winners.insert("a.dat".to_string(), "old".to_string());
        winners.insert("*.dat".to_string(), "new".to_string());
        assert!(
            shadowed_mods(&entries, &winners, None).is_empty(),
            "conflicting winner claims are a different problem, not shadowing"
        );
    }

    fn fixture_entry(target: &str, providers: &[&str]) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::Data,
            providers: providers.iter().map(|id| id.to_string()).collect(),
            claims: Vec::new(),
        };
    }
}
