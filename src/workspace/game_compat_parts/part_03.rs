
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the evaluated install under judgment is what these name.
    const SAMPLE_BUILD: u64 = 100;
    const SAMPLE_GENERATION: u64 = 2;
    const SAMPLE_TWO: usize = 2;

    #[test]
    fn evaluates_supported_unsupported_and_unknown()
    {
        let info = info();
        let compatible = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&["sa-1.0-us"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(compatible.status, GameCompatStatus::Compatible);
        let unsupported = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                unsupported: vec![range_limits(&["sa-1.0-us"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(unsupported.status, GameCompatStatus::ExplicitIncompatible);
        let missing = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&["sa-steam"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(missing.status, GameCompatStatus::ExplicitIncompatible);
        let predicate = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&[], Some(">=1.0 <1.01"))],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(predicate.status, GameCompatStatus::Compatible);
        let unknown = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![GameVersionRange {
                    min_build: Some(SAMPLE_BUILD),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(unknown.status, GameCompatStatus::Unknown);
        let none = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility::default()),
            &info,
        );
        assert_eq!(none.status, GameCompatStatus::NotDeclared);
    }

    fn info() -> GameVersionInfo
    {
        return GameVersionInfo {
            adapter: "gta-sa".to_string(),
            variant: "sa-1.0-us".to_string(),
            numeric_version: Some("1.0".to_string()),
            display: "1.0 US".to_string(),
            ..Default::default()
        };
    }

    fn parse_game_config(compatibility: ModGameCompatibility) -> ModConfigJson
    {
        return ModConfigJson {
            id: "m".to_string(),
            name: None,
            package: PathBuf::from("x"),
            source_root: None,
            enabled: true,
            shape: None,
            review: None,
            requires: Vec::new(),
            conflicts: Vec::new(),
            priority_above: Vec::new(),
            manual_payloads: Vec::new(),
            package_metadata: Vec::new(),
            available_options: Vec::new(),
            included_options: Vec::new(),
            notes: Vec::new(),
            readme_order: Vec::new(),
            readme_conflicts: Vec::new(),
            install_roots: Vec::new(),
            release_version: None,
            version_scheme: None,
            update_source: None,
            update_policy: None,
            game_compatibility: Some(compatibility),
        };
    }

    fn range_limits(variants: &[&str], predicate: Option<&str>) -> GameVersionRange
    {
        return GameVersionRange {
            variants: variants.iter().map(|variant| variant.to_string()).collect(),
            predicate: predicate.map(str::to_string),
            ..Default::default()
        };
    }

    #[test]
    fn readme_heuristic_reads_supported_and_unsupported_versions()
    {
        let compatibility = compat_from_readme_text(
            "readme.txt",
            "This mod requires GTA San Andreas 1.0 US. Do not use with the Steam version.",
        )
        .fixture("compatibility");
        assert_eq!(compatibility.origin, "readme");
        assert!(!compatibility.confirmed);
        assert_eq!(compatibility.mode, "warn");
        assert!(compatibility
            .supported
            .iter()
            .any(|range| range.variants == vec!["sa-1.0-us"]));
        assert!(compatibility
            .unsupported
            .iter()
            .any(|range| range.variants == vec!["sa-steam"]));
        assert!(!compatibility
            .unsupported
            .iter()
            .any(|range| range.variants.contains(&"sa-1.0-us".to_string())));
        assert!(compatibility.evidence.as_deref().unwrap_or("").contains("readme.txt line 1"));
    }

    #[test]
    fn readme_heuristic_ignores_other_software_and_games()
    {
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires .NET 1.0 and GTA San Andreas.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires GTA IV 1.0.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Place the files in the game folder.",
        )
        .is_none());
    }

    #[test]
    fn refresh_persists_and_detects_a_change()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create root");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let first = refresh_game_version(&root).fixture("first");
        assert_eq!(first.info.adapter, "gta-sa");
        assert_eq!(first.info.variant, "sa-unknown");
        assert!(!first.changed);
        fs::write(root.join("gta_sa.exe"), b"exe-updated-longer").fixture("update exe");
        let second = refresh_game_version(&root).fixture("second");
        assert!(second.changed);
        assert_eq!(second.info.generation, SAMPLE_GENERATION);
        assert_eq!(second.previous_display.as_deref(), Some("unreadable"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_field_added_to_the_record_is_not_a_game_update()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-legacy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create root");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let first = refresh_game_version(&root).fixture("first");
        assert!(!first.changed);
        // Simulate a record written before steam_last_updated/exe_fingerprint
        // were recorded.
        let path = state_directory(&root).join("game").join("version.json");
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).fixture("record")).fixture("json");
        value.as_object_mut().fixture("object").remove("steam_last_updated");
        value.as_object_mut().fixture("object").remove("exe_fingerprint");
        fs::write(&path, serde_json::to_string(&value).fixture("json")).fixture("write legacy");
        let second = refresh_game_version(&root).fixture("second");
        assert!(
            !second.changed,
            "recording a previously absent field must not look like a game update"
        );
        assert_eq!(second.info.generation, first.info.generation);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Imported mods and the compatibility fragment each config carries.
    const SAMPLE_COMPAT_PAYLOADS: [(&str, &str); 2] = [
        (
            "m1",
            r#","game_compatibility":{"unsupported":[{"variants":["sa-1.0-eu"]}],"mode":"block","origin":"manual","confidence":1.0,"confirmed":true}"#,
        ),
        ("m2", ""),
    ];

    #[test]
    fn evaluates_every_imported_mod_against_a_version()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-all-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mods = state_directory(&root).join("mods");
        for (id, compatibility) in SAMPLE_COMPAT_PAYLOADS
        {
            let directory = mods.join(id);
            fs::create_dir_all(&directory).fixture("mod dir");
            fs::write(
                directory.join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","enabled":true{compatibility}}}"#
                ),
            )
            .fixture("mod config");
        }
        let info = GameVersionInfo {
            version: 1,
            adapter: "gta-sa".to_string(),
            variant: "sa-1.0-eu".to_string(),
            display: "1.0 EU".to_string(),
            detected_unix: 1,
            generation: 1,
            ..Default::default()
        };
        let evaluated = evaluate_all_game_compat(&root, &info);
        assert_eq!(evaluated.len(), SAMPLE_TWO);
        let incompatible = evaluated
            .iter()
            .find(|(id, _)| id == "m1")
            .fixture("m1");
        assert_eq!(
            incompatible.1.status,
            GameCompatStatus::ExplicitIncompatible
        );
        let undeclared = evaluated
            .iter()
            .find(|(id, _)| id == "m2")
            .fixture("m2");
        assert_eq!(undeclared.1.status, GameCompatStatus::NotDeclared);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
