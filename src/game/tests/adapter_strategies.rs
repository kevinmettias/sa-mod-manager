//! Tests that each per-game strategy (placement, content rules, runtime logs, bootstrap, adoption, catalog, saves) answers for every adapter.

use super::*;

/// Fixture values: the adapter tables under judgment are what these name.
pub(super) const IV_LOG_COUNT: usize = 3;

pub(super) const IV_LINE_LIMIT: usize = 30;

pub(super) const V_LOG_COUNT: usize = 2;

pub(super) const SA_LINE_LIMIT: usize = 20;

pub(super) const SR2_CHECK_COUNT: usize = 5;

pub(super) const THIRD_CHECK_INDEX: usize = 2;

pub(super) const LAA_EXECUTABLE_COUNT: usize = 2;

pub(super) const DOCUMENT_FOLDER_COUNT: usize = 2;

#[test]
fn asset_families_are_evidence_scoped_per_adapter()
{
    assert_eq!(GameAdapterId::GtaSa.asset_family("TXD"), Some("texture"));
    assert_eq!(GameAdapterId::GtaSa.asset_family("dff"), Some("model"));
    assert_eq!(GameAdapterId::GtaIv.asset_family("wtd"), Some("texture"));
    assert_eq!(GameAdapterId::GtaIv.asset_family("wdr"), Some("model"));
    assert_eq!(GameAdapterId::GtaV.asset_family("ytd"), Some("texture"));
    assert_eq!(GameAdapterId::GtaV.asset_family("ydr"), Some("model"));
    assert_eq!(GameAdapterId::GtaSa.asset_family("ini"), None);
    assert_eq!(GameAdapterId::SaintsRow2.asset_family("txd"), None);
    assert_eq!(GameAdapterId::SaintsRow3.asset_family("xtbl"), None);
}

#[test]
fn save_and_user_data_file_names_are_adapter_specific()
{
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("GTASAsf2.b"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("gta_sa.set"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("CINFO.BIN"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("stream.ini"));
    assert!(!GameAdapterId::GtaSa.is_user_data_file_name("data/handling.cfg"));
    assert!(GameAdapterId::SaintsRow3.is_user_data_file_name("sr3save_02.sr3s_pc"));
    assert!(GameAdapterId::SaintsRow3.is_user_data_file_name("sr3save_02.sr3s"));
    assert!(GameAdapterId::SaintsRow3Remastered.is_save_file_name("sr3save_02.sr3s"));
    // Only GTA SA has the extra profile files today.
    assert!(!GameAdapterId::GtaV.is_user_data_file_name("cinfo.bin"));
}

#[test]
fn every_save_path_uses_one_classification_predicate()
{
    // Save scanning, snapshot selection, package content classification and
    // copy protection all ask the adapter, which asks its scan kind. A second
    // hand-written list in any of them drifted before (`.sr3s` was missing
    // from package classification and copy protection).
    for adapter in SAMPLE_ADAPTERS
    {
        let kind = adapter.save_scan_kind();
        for name in [
            "GTASAsf1.b",
            "SGTA400",
            "SGTA50001",
            "slot1.bbsave",
            "sr3save_01.sr3s_pc",
            "sr3save_01.sr3s",
            "notes.txt",
        ]
        {
            assert_eq!(
                adapter.is_save_file_name(name),
                kind.matches_file_name(name),
                "{} disagrees on {name}",
                adapter.as_str()
            );
        }
    }
    assert!(GameAdapterId::SaintsRow3.save_scan_kind().matches_file_name("sr3save_01.sr3s"));
    assert!(GameAdapterId::SaintsRow3Remastered.save_scan_kind().matches_file_name("sr3save_01.sr3s"));
    assert_eq!(GameAdapterId::GtaIv.save_scan_kind().slot_for("SGTA407"), Some(7));
    assert_eq!(GameAdapterId::GtaV.save_scan_kind().slot_for("SGTA50015"), Some(15));
    assert_eq!(GameAdapterId::GtaSa.save_scan_kind().slot_for("GTASAsf2.b"), Some(2));
    assert_eq!(GameAdapterId::SaintsRow3.save_scan_kind().slot_for("sr3save_01.sr3s"), None);
}

/// The adapter ids the policy surface must answer for.
pub(super) const SAMPLE_ADAPTERS: [GameAdapterId; 6] = [
    GameAdapterId::GtaSa,
    GameAdapterId::GtaIv,
    GameAdapterId::GtaV,
    GameAdapterId::SaintsRow2,
    GameAdapterId::SaintsRow3,
    GameAdapterId::SaintsRow3Remastered,
];

#[test]
fn target_placement_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaIv.target_root(&TargetKind::ASI, &root, "pkg"),
        root.join("plugins")
    );
    assert_eq!(
        GameAdapterId::GtaIv.target_root(&TargetKind::SCRIPTS, &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        GameAdapterId::GtaV.target_root(&TargetKind::ASI, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaV.target_root(&TargetKind::SCRIPTS, &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.target_root(&TargetKind::ASI, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaSa.target_root(&TargetKind::ASI, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaSa.target_root(&TargetKind::CLEO_PLUGIN, &root, "pkg"),
        root.join("CLEO").join("cleo_plugins")
    );
}

#[test]
fn placement_selection_is_authoritative()
{
    let root = PathBuf::from("game");
    // Reporting and execution resolve the same selected id for every adapter.
    for adapter in SAMPLE_ADAPTERS
    {
        let selected = adapter.strategy_selection().placement;
        let strategy = adapter.placement_strategy();
        assert_eq!(strategy.id(), selected, "{}", adapter.as_str());
        for kind in [
            TargetKind::ASI,
            TargetKind::CLEO,
            TargetKind::CLEO_PLUGIN,
            TargetKind::SCRIPTS,
            TargetKind::MODLOADER,
        ]
        {
            assert_eq!(
                adapter.target_root(&kind, &root, "pkg"),
                strategy.target_root(&kind, &root, "pkg"),
                "{} places a target as its selected strategy does",
                adapter.as_str()
            );
        }
    }
    // Changing the selected id changes execution: GTA IV selecting `modloader`
    // routes CLEO plug-ins as the ModLoader placement strategy does.
    let mut changed = GameAdapterId::GtaIv.strategy_selection();
    changed.placement = PlacementStrategy::ModLoader.id().to_string();
    let resolved = PlacementStrategy::from_id(&changed.placement).expect("a registered placement strategy");
    assert_eq!(
        resolved.target_root(&TargetKind::CLEO_PLUGIN, &root, "pkg"),
        root.join("CLEO").join("cleo_plugins")
    );
    assert_eq!(
        resolved.overlay_target(&root, "update/update.rpf"),
        None,
        "and the overlay follows the selected strategy too"
    );
    // Every registered strategy round-trips through its id.
    for strategy in PlacementStrategy::ALL
    {
        assert_eq!(PlacementStrategy::from_id(strategy.id()), Some(strategy));
    }
}

#[test]
fn a_package_destination_map_places_content()
{
    let spec = crate::capabilities::package_store::PlacementSpec {
        destinations: BTreeMap::from([
            (
                DestinationId::parse("direct-managed").expect("valid destination id"),
                "mods/{package}".to_string(),
            ),
            (
                DestinationId::parse("asi").expect("valid destination id"),
                "plugins".to_string(),
            ),
        ]),
        overlay_folders: vec!["Data".to_string(), "Scripts".to_string()],
        root_aliases: vec!["Seventh Game".to_string()],
        game_directories: vec!["data".to_string(), "scripts".to_string()],
        readme_asset_folders: vec!["data".to_string(), "models".to_string()],
        readme_targets: BTreeMap::new(),
        keep_unknown_folders: true,
        preserve_source_trees: true,
    };
    let map = DestinationMap::from_spec(&spec);
    let root = PathBuf::from("game");
    assert_eq!(
        map.target_root(&TargetKind::DIRECT_MANAGED, &root, "pkg"),
        root.join("mods").join("pkg")
    );
    assert_eq!(
        map.target_root(&TargetKind::ASI, &root, "pkg"),
        root.join("plugins")
    );
    assert_eq!(
        map.target_root(&TargetKind::SCRIPTS, &root, "pkg"),
        root,
        "an unmapped kind installs at the game root"
    );
    assert_eq!(
        map.overlay_target(&root, "Author/Main/Scripts/mod.sev"),
        Some(root.join("Scripts").join("mod.sev"))
    );
    assert_eq!(
        map.overlay_target(&root, "Seventh Game/Data/pack.sev"),
        Some(root.join("Data").join("pack.sev"))
    );
    assert_eq!(map.overlay_target(&root, "random/file.sev"), None);
    assert!(map.keeps_unknown_folders());
}

#[test]
fn overlay_recognition_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaV.overlay_target(&root, "update/update.rpf"),
        Some(root.join("update").join("update.rpf"))
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.overlay_target(&root, "Mods/MyMod/x.xtbl"),
        Some(root.join("Mods").join("MyMod").join("x.xtbl"))
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.overlay_target(&root, "optional_mod_stuff/x.xtbl"),
        None
    );
    assert_eq!(
        GameAdapterId::GtaSa.overlay_target(&root, "update/update.rpf"),
        None
    );
}

#[test]
fn package_content_rules_are_adapter_strategies()
{
    assert!(GameAdapterId::GtaIv.has_scripts_folder());
    assert!(GameAdapterId::GtaV.has_scripts_folder());
    assert!(!GameAdapterId::GtaSa.has_scripts_folder());
    assert!(GameAdapterId::SaintsRow3.is_mods_folder_mod_root());
    assert!(!GameAdapterId::GtaV.is_mods_folder_mod_root());
    assert!(GameAdapterId::GtaV.has_add_on_delivery_support());
    assert!(!GameAdapterId::GtaIv.has_add_on_delivery_support());
    assert!(GameAdapterId::GtaSa.has_sa_runtime_mechanics());
    assert!(!GameAdapterId::SaintsRow2.has_sa_runtime_mechanics());
}

#[test]
fn every_adapter_answers_the_policy_surface()
{
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(!adapter.as_str().is_empty());
        assert!(!adapter.display_name().is_empty());
        assert!(
            !adapter.placement_rules().is_empty(),
            "{} has no placement guidance",
            adapter.as_str()
        );
        let locations = adapter.save_locations();
        assert!(
            !locations.documents_folders.is_empty()
                || locations.steam_app_id.is_some()
                || locations.local_app_data_folder.is_some(),
            "{} declares no save location",
            adapter.as_str()
        );
        adapter.save_snapshot_kind();
        adapter.save_scan_kind();
        adapter.bootstrap_kind();
        adapter.runtime_log_files();
        adapter.variant_folder_tokens();
    }
}

#[test]
fn runtime_logs_are_an_adapter_strategy()
{
    let iv = GameAdapterId::GtaIv.runtime_log_files();
    assert_eq!(iv.len(), IV_LOG_COUNT);
    let iv_first = iv.first().expect("a GTA IV runtime log");
    assert_eq!(iv_first.path, "ScriptHook.log");
    assert_eq!(iv_first.lines, IV_LINE_LIMIT);
    let v = GameAdapterId::GtaV.runtime_log_files();
    assert_eq!(v.len(), V_LOG_COUNT);
    assert_eq!(v.first().expect("a GTA V runtime log").path, "ScriptHookV.log");
    let sa = GameAdapterId::GtaSa.runtime_log_files();
    assert_eq!(sa.first().expect("a San Andreas runtime log").path, "modloader/modloader.log");
    let sa_second = sa.get(1).expect("a second San Andreas runtime log");
    assert_eq!(sa_second.path, "cleo.log");
    assert_eq!(sa_second.lines, SA_LINE_LIMIT);
    assert!(
        GameAdapterId::SaintsRow2.runtime_log_files().is_empty(),
        "Saints Row has no dedicated runtime log and must not inherit San Andreas's"
    );
}

#[test]
fn load_order_strategy_ids_resolve_and_follow_selection()
{
    use crate::game::LoadOrderStrategy;
    assert_eq!(
        GameAdapterId::GtaSa.load_order_strategy(),
        LoadOrderStrategy::ModLoaderPriority
    );
    assert_eq!(GameAdapterId::GtaIv.load_order_strategy(), LoadOrderStrategy::AsiAlpha);
    assert_eq!(GameAdapterId::GtaV.load_order_strategy(), LoadOrderStrategy::AsiAlpha);
    assert_eq!(
        GameAdapterId::SaintsRow2.load_order_strategy(),
        LoadOrderStrategy::None
    );
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        assert_eq!(
            adapter.load_order_strategy().id(),
            adapter.strategy_selection().load_order,
            "{} reported load order is the strategy that runs",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_load_order_policy_matches_the_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let spec = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    package.load_order.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares load-order data");
        assert_eq!(
            LoadOrderStrategy::from_package_strategy(&spec.strategy),
            adapter.load_order_strategy(),
            "{} load order strategy",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_placement_readme_vocabulary_matches_compiled_paths()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let root = PathBuf::from("game");
    let cases = [
        (
            GameAdapterId::GtaSa,
            "GTA San Andreas\\data\\handling.cfg",
        ),
        (GameAdapterId::GtaIv, "GTAIV\\common\\data\\handling.dat"),
        (GameAdapterId::GtaV, "GTAV\\update\\x64\\dlcpacks\\pack"),
        (GameAdapterId::SaintsRow2, "mods\\MyMod\\x.xtbl"),
        (GameAdapterId::SaintsRow3, "mods\\MyMod\\x.xtbl"),
        (
            GameAdapterId::SaintsRow3Remastered,
            "mods\\MyMod\\x.xtbl",
        ),
    ];
    for (adapter, line) in cases
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved = set
            .resolved(&record.id)
            .expect("bundled adapter package resolves");
        let placement = resolved
            .placement
            .as_ref()
            .expect("bundled adapter package declares placement data");
        let map = DestinationMap::from_spec(placement);
        assert_eq!(
            map.readme_path_target(&root, line),
            adapter.readme_path_target(&root, line),
            "{} readme path for `{line}`",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_adopt_data_matches_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let cases = [
        (GameAdapterId::GtaSa, "modloader", Vec::<String>::new()),
        (
            GameAdapterId::GtaIv,
            "loose",
            vec!["plugins".to_string(), "scripts".to_string()],
        ),
        (
            GameAdapterId::GtaV,
            "loose",
            vec![
                "mods".to_string(),
                "scripts".to_string(),
                "lml".to_string(),
                "plugins".to_string(),
            ],
        ),
        (GameAdapterId::SaintsRow2, "mods-tree", Vec::new()),
        (GameAdapterId::SaintsRow3, "mods-tree", Vec::new()),
        (
            GameAdapterId::SaintsRow3Remastered,
            "mods-tree",
            Vec::new(),
        ),
    ];
    for (adapter, style, folders) in cases
    {
        let spec = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    package.adopt.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares adopt data");
        assert_eq!(spec.style, style, "{} adopt style", adapter.as_str());
        assert_eq!(spec.folders, folders, "{} adopt folders", adapter.as_str());
        let declared_bootstrap: Vec<(String, String)> = spec
            .bootstrap
            .iter()
            .map(|item| (item.label.clone(), item.path.clone()))
            .collect();
        let compiled_bootstrap: Vec<(String, String)> = adapter
            .adopt_bootstrap_items()
            .iter()
            .map(|(label, path)| ((*label).to_string(), (*path).to_string()))
            .collect();
        assert_eq!(
            declared_bootstrap,
            compiled_bootstrap,
            "{} adopt bootstrap items",
            adapter.as_str()
        );
        if adapter == GameAdapterId::SaintsRow2
        {
            assert_eq!(spec.runtime_patch_names, vec!["juiced".to_string()]);
            assert_eq!(
                spec.runtime_patch_prefixes,
                vec!["juiced -".to_string(), "juiced-".to_string()]
            );
        }
        for name in ["JUICED", "JUICED - Patch 1.9", "juiced-1", "MyMod"]
        {
            let lower = name.to_ascii_lowercase();
            let declared_patch = spec
                .runtime_patch_names
                .iter()
                .any(|known| known == &lower)
                || spec
                    .runtime_patch_prefixes
                    .iter()
                    .any(|prefix| lower.starts_with(prefix));
            assert_eq!(
                declared_patch,
                adapter.is_runtime_patch_folder(name),
                "{} runtime patch folder {name}",
                adapter.as_str()
            );
        }
    }
}

#[test]
fn bundled_readme_vocabulary_matches_the_compiled_loader_phrases()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let spec = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    Some(package.readme.as_ref())
                }
                _ => None,
            })
            .expect("bundled adapter package");
        let (names, veto, free) = match spec
        {
            Some(spec) =>
            {
                (
                    spec.loader_names.clone(),
                    spec.loader_veto_phrases.clone(),
                    spec.loader_free_phrases.clone(),
                )
            }
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        assert_eq!(
            names,
            adapter
                .loader_readme_names()
                .iter()
                .map(|phrase| (*phrase).to_string())
                .collect::<Vec<_>>(),
            "{} loader names",
            adapter.as_str()
        );
        assert_eq!(
            veto,
            adapter
                .placement_veto_phrases()
                .iter()
                .map(|phrase| (*phrase).to_string())
                .collect::<Vec<_>>(),
            "{} loader veto phrases",
            adapter.as_str()
        );
        assert_eq!(
            free,
            adapter
                .loader_free_phrases()
                .iter()
                .map(|phrase| (*phrase).to_string())
                .collect::<Vec<_>>(),
            "{} loader free phrases",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_deployment_and_conflict_policies_match_compiled_strategies()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let package = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    Some(package)
                }
                _ => None,
            })
            .expect("bundled adapter package");
        let deployment = package
            .deployment
            .as_ref()
            .expect("bundled package declares deployment data");
        assert_eq!(
            deployment.strategy,
            adapter.deployment_strategy().id(),
            "{} deployment strategy",
            adapter.as_str()
        );
        let conflicts = package
            .conflicts
            .as_ref()
            .expect("bundled package declares conflicts data");
        assert_eq!(
            conflicts.strategy,
            adapter.conflict_strategy().id(),
            "{} conflict strategy",
            adapter.as_str()
        );
        assert_eq!(
            crate::game_strategies::has_game_resource_file_merge_with(
                ConflictStrategy::from_id(&conflicts.strategy).expect("valid conflict strategy"),
                "modloader/ModA/data/handling.cfg"
            ),
            adapter.has_game_resource_file_merge("modloader/ModA/data/handling.cfg"),
            "{} merge semantics",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_compatibility_data_matches_the_compiled_manual_and_addon_rules()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let extensions = [
        "img", "rpf", "wtd", "wad", "dff", "txd", "dat", "wdr", "wft", "wbn", "ydr", "yft",
        "ydd", "ymap", "oiv", "vcdiff", "xdelta", "txt", "asi",
    ];
    let scratch = env::temp_dir().join(format!(
        "sa-mod-manager-compatibility-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&scratch).expect("create test root");
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved = set
            .resolved(&record.id)
            .expect("bundled adapter package resolves");
        let spec = resolved
            .compatibility
            .as_ref()
            .expect("bundled adapter package declares compatibility data");
        for extension in extensions
        {
            let declared = spec
                .manual_payloads
                .iter()
                .find(|rule| rule.extensions.iter().any(|known| known == extension))
                .map(|rule| (rule.tool.as_str(), rule.reason.as_str()));
            let compiled = adapter.manual_payload_rule(extension);
            assert_eq!(
                declared,
                compiled,
                "{} manual payload rule for .{extension}",
                adapter.as_str()
            );
            let declared_installer = spec
                .installer_package_extensions
                .iter()
                .any(|known| known == extension);
            assert_eq!(
                declared_installer,
                adapter.is_installer_package_extension(extension),
                "{} installer package rule for .{extension}",
                adapter.as_str()
            );
            let declared_tool_step = spec
                .tool_step_extensions
                .iter()
                .any(|known| known == extension);
            assert_eq!(
                declared_tool_step,
                adapter.is_tool_step_extension(extension),
                "{} tool step rule for .{extension}",
                adapter.as_str()
            );
            assert_eq!(
                spec.content.loose_extensions.iter().any(|known| known == extension),
                adapter.loose_content_extensions().contains(&extension),
                "{} loose content extension `{extension}`",
                adapter.as_str()
            );
        }
        assert_eq!(
            spec.content.loose_overlay_folder.as_deref(),
            adapter.loose_overlay_folder(),
            "{} loose overlay folder",
            adapter.as_str()
        );
        let compiled_loose_folders: Vec<String> = adapter
            .loose_game_folders()
            .iter()
            .map(|folder| (*folder).to_string())
            .collect();
        assert_eq!(
            spec.content.loose_game_folders,
            compiled_loose_folders,
            "{} loose game folders",
            adapter.as_str()
        );
        assert_eq!(
            spec.content.game_directories_below_root_only,
            adapter.is_game_directories_below_root_only(),
            "{} game directories below root only",
            adapter.as_str()
        );
        assert_eq!(
            spec.content.scripts_folder_root,
            adapter.has_scripts_folder(),
            "{} scripts folder root",
            adapter.as_str()
        );
        assert_eq!(
            spec.content.mods_folder_mod_root,
            adapter.is_mods_folder_mod_root(),
            "{} Mods folder mod root",
            adapter.as_str()
        );
        assert_eq!(
            spec.content.add_on_delivery_support,
            adapter.has_add_on_delivery_support(),
            "{} add-on delivery support",
            adapter.as_str()
        );
        assert_eq!(
            spec.content.is_64_bit,
            adapter.is_64_bit_game(),
            "{} 64-bit game",
            adapter.as_str()
        );
        let compiled_variants: Vec<String> = adapter
            .variant_folder_tokens()
            .iter()
            .map(|token| (*token).to_string())
            .collect();
        assert_eq!(
            spec.content.variant_folders,
            compiled_variants,
            "{} variant folders",
            adapter.as_str()
        );
        for extension in [
            "txd", "dff", "wtd", "ytd", "wdd", "wdr", "ydr", "yft", "txt", "xtbl",
        ]
        {
            let declared_family = spec
                .content
                .asset_families
                .iter()
                .find(|family| family.extensions.iter().any(|known| known == extension))
                .map(|family| family.family.as_str());
            assert_eq!(
                declared_family,
                adapter.asset_family(extension),
                "{} asset family for .{extension}",
                adapter.as_str()
            );
        }
        for target in [
            "models/car.dff",
            "data/handling.cfg",
            "text/american.gxt",
            "anim/anim.img",
            "audio/x.wav",
            "scripts/main.asi",
            "CLEO/x.cs",
            "modloader/x.asi",
        ]
        {
            let first = target.split('/').next().unwrap_or_default().to_ascii_lowercase();
            let declared_overlay = spec
                .content
                .modloader_overlay_folders
                .iter()
                .any(|folder| folder == &first);
            assert_eq!(
                declared_overlay,
                adapter.is_modloader_overlay_target(target),
                "{} modloader overlay target {target}",
                adapter.as_str()
            );
        }
        let saves_record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved_saves = set
            .resolved(&saves_record.id)
            .expect("bundled adapter package resolves");
        let package_saves = resolved_saves.saves.as_ref();
        for name in [
            "gta_sa.set",
            "cinfo.bin",
            "adjustable.cfg",
            "stream.ini",
            "fastman92limitadjuster.asi",
            "notes.txt",
            "GTASAsf2.b",
            "SGTA400",
            "sr3save_01.sr3s",
            "slot1.bbsave",
        ]
        {
            let lower = name.to_ascii_lowercase();
            let declared_user_data = spec
                .content
                .user_data_suffixes
                .iter()
                .any(|suffix| lower.ends_with(suffix))
                || spec.content.user_data_names.iter().any(|known| known == &lower)
                || spec
                    .content
                    .user_data_prefixes
                    .iter()
                    .any(|prefix| lower.starts_with(prefix))
                || package_saves.is_some_and(|saves| saves.matches_file_name(name));
            assert_eq!(
                declared_user_data,
                adapter.is_user_data_file_name(name),
                "{} user data classification for {name}",
                adapter.as_str()
            );
        }
        let compiled_addon = adapter.add_on_pack_registration_reason("MyPack/dlc.rpf").is_some();
        assert_eq!(
            spec.addon_packs.is_some(),
            compiled_addon,
            "{} add-on pack registration",
            adapter.as_str()
        );
        if let Some(addon) = &spec.addon_packs
        {
            let absent = adapter.needs_pack_listing(&scratch, "MyPack/dlc.rpf");
            let declared_absent = !scratch.join(&addon.official_folder).join("MyPack").is_dir();
            assert_eq!(declared_absent, absent);
            let pack = scratch.join(&addon.official_folder).join("MyPack");
            fs::create_dir_all(&pack).expect("create pack fixture");
            let present = adapter.needs_pack_listing(&scratch, "MyPack/dlc.rpf");
            let declared_present = !scratch.join(&addon.official_folder).join("MyPack").is_dir();
            assert_eq!(declared_present, present);
            assert!(!present, "an official pack needs no listing");
            fs::remove_dir_all(&pack).expect("remove pack fixture");
        }
    }
    fs::remove_dir_all(&scratch).expect("remove test root");
}

#[test]
fn bundled_discovery_data_covers_the_compiled_executables()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let mut declared: Vec<String> = Vec::new();
    for record in set.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            panic!("bundled package {} did not load: {:?}", record.id, record.outcome);
        };
        if !package.is_compiled_adapter()
        {
            continue;
        }
        let discovery = package
            .discovery
            .as_ref()
            .expect("bundled game package declares discovery data");
        declared.extend(
            discovery
                .executables
                .iter()
                .map(|name| name.to_ascii_lowercase()),
        );
    }
    declared.sort();
    declared.dedup();
    let mut compiled: Vec<String> = crate::constants::game_executable_names()
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    compiled.sort();
    compiled.dedup();
    assert_eq!(
        declared, compiled,
        "bundled discovery executables cover the compiled game executable table"
    );
}

#[test]
fn bundled_launch_data_covers_the_compiled_platform_launcher_tables()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let compiled_launchers: Vec<(String, String)> = crate::constants::platform_launcher_programs()
        .iter()
        .map(|(program, folder)| (program.to_string(), folder.to_string()))
        .collect();
    let mut declared_games: Vec<String> = Vec::new();
    for adapter in [GameAdapterId::GtaIv, GameAdapterId::GtaV]
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved = set
            .resolved(&record.id)
            .expect("bundled adapter package resolves");
        let spec = resolved
            .launch
            .as_ref()
            .expect("bundled adapter package declares launch data");
        assert!(
            spec.direct_programs.is_empty(),
            "{} game programs hand off to a launcher rather than running the game directly",
            adapter.as_str()
        );
        declared_games.extend(spec.platform_launcher_games.iter().cloned());
        let declared_launchers: Vec<(String, String)> = spec
            .platform_launchers
            .iter()
            .map(|launcher| (launcher.program.clone(), launcher.folder.clone()))
            .collect();
        assert_eq!(
            declared_launchers, compiled_launchers,
            "{} platform launchers",
            adapter.as_str()
        );
    }
    let expected_games: Vec<String> = crate::constants::platform_launcher_game_programs()
        .iter()
        .map(|game| game.to_ascii_lowercase())
        .collect();
    declared_games.sort();
    declared_games.dedup();
    let mut expected_sorted = expected_games.clone();
    expected_sorted.sort();
    expected_sorted.dedup();
    assert_eq!(declared_games, expected_sorted);
}

#[test]
fn bundled_game_metadata_matches_the_compiled_integrations()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let scratch = env::temp_dir().join(format!(
        "sa-mod-manager-package-metadata-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&scratch).expect("create test root");
    let cases = [
        (GameAdapterId::GtaSa, "gta_sa.exe", "GTA San Andreas", "gtasanandreas", "gtasa"),
        (GameAdapterId::GtaIv, "GTAIV.exe", "GTA IV / EFLC", "gta4", "gta4"),
        (GameAdapterId::GtaV, "GTA5.exe", "GTA V", "gta5", "gta5"),
        (GameAdapterId::SaintsRow2, "SR2_pc.exe", "Saints Row 2", "saintsrow2", "saintsrow2"),
        (
            GameAdapterId::SaintsRow3,
            "SaintsRowTheThird.exe",
            "Saints Row: The Third",
            "saintsrowthethird",
            "saintsrowthethird",
        ),
        (
            GameAdapterId::SaintsRow3Remastered,
            "SRTTR.exe",
            "Saints Row: The Third Remastered",
            "saintsrowthethirdremastered",
            "saintsrowthethirdremastered",
        ),
    ];
    for (adapter, exe, name, nexus, vortex) in cases
    {
        let metadata = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    package.metadata.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares game metadata");
        assert_eq!(metadata.name.as_deref(), Some(name), "{} name", adapter.as_str());
        assert_eq!(metadata.nexus.as_deref(), Some(nexus), "{} nexus domain", adapter.as_str());
        assert_eq!(metadata.vortex.as_deref(), Some(vortex), "{} vortex bucket", adapter.as_str());
        assert_eq!(
            metadata
                .modloader_runtime
                .unwrap_or_else(|| adapter.has_sa_runtime_mechanics()),
            adapter.has_sa_runtime_mechanics(),
            "{} modloader runtime mechanics",
            adapter.as_str()
        );
        assert_eq!(
            metadata.online_services,
            Some(adapter.has_online_services()),
            "{} online services",
            adapter.as_str()
        );
        assert_eq!(
            metadata.offline_launch_args,
            adapter
                .verified_offline_launch_arguments()
                .iter()
                .map(|argument| (*argument).to_string())
                .collect::<Vec<_>>(),
            "{} verified offline launch arguments",
            adapter.as_str()
        );

        let root = scratch.join(adapter.as_str());
        fs::create_dir_all(&root).expect("create game fixture");
        fs::write(root.join(exe), b"exe").expect("write executable fixture");
        assert_eq!(
            crate::workspace::default_nexus_domain(&root),
            Some(nexus.to_string()),
            "{} compiled Nexus domain",
            adapter.as_str()
        );
        assert_eq!(
            crate::workspace::vortex_game_for_root(&root),
            Some(vortex.to_string()),
            "{} compiled Vortex bucket",
            adapter.as_str()
        );
    }
    fs::remove_dir_all(&scratch).expect("remove test root");
}

#[test]
fn bundled_bootstrap_data_matches_the_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let spec = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    package.bootstrap.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares bootstrap data");
        let exe = adapter.runtime_executable().expect("Saints Row runtime executable");
        let mut expected_checks = vec![(
            "exe".to_string(),
            "Saints Row executable".to_string(),
            exe.to_string(),
            true,
            false,
        )];
        for check in adapter.runtime_checks()
        {
            expected_checks.push((
                check.id.to_string(),
                check.label.to_string(),
                check.relative.to_string(),
                check.required,
                check.directory,
            ));
        }
        let declared_checks: Vec<(String, String, String, bool, bool)> = spec
            .checks
            .iter()
            .map(|check| {
                (
                    check.id.clone(),
                    check.label.clone(),
                    check.path.clone(),
                    check.required,
                    check.directory,
                )
            })
            .collect();
        assert_eq!(declared_checks, expected_checks, "{} bootstrap checks", adapter.as_str());
        let expected_laa: Vec<(String, String, String, String)> = adapter
            .large_address_aware_executables()
            .iter()
            .map(|exe| {
                (
                    adapter.large_address_aware_id(exe),
                    adapter.large_address_aware_label(exe),
                    (*exe).to_string(),
                    adapter.large_address_aware_missing_detail().to_string(),
                )
            })
            .collect();
        let declared_laa: Vec<(String, String, String, String)> = spec
            .large_address_aware
            .iter()
            .map(|laa| {
                (
                    laa.id.clone(),
                    laa.label.clone(),
                    laa.path.clone(),
                    laa.missing_detail.clone(),
                )
            })
            .collect();
        assert_eq!(declared_laa, expected_laa, "{} large-address-aware checks", adapter.as_str());
    }
}

#[test]
fn bundled_runtime_logs_match_the_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
    ]
    {
        let diagnostics = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter)) =>
                {
                    package.diagnostics.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares diagnostics data");
        let declared: Vec<(String, usize)> = diagnostics
            .runtime_logs
            .iter()
            .map(|log| (log.path.clone(), log.lines))
            .collect();
        let compiled: Vec<(String, usize)> = adapter
            .runtime_log_files()
            .iter()
            .map(|log| (log.path.to_string(), log.lines))
            .collect();
        assert_eq!(declared, compiled, "{} runtime logs", adapter.as_str());
    }
}

#[test]
fn bundled_placement_data_matches_the_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let root = PathBuf::from("game");
    let cases = [
        (GameAdapterId::GtaSa, "update/update.rpf"),
        (GameAdapterId::GtaIv, "update/pc"),
        (GameAdapterId::GtaV, "update/update.rpf"),
        (GameAdapterId::SaintsRow2, "mods/MyMod/x.xtbl"),
        (GameAdapterId::SaintsRow3, "mods/MyMod/x.xtbl"),
        (GameAdapterId::SaintsRow3Remastered, "mods/MyMod/x.xtbl"),
    ];
    for (adapter, overlay_source) in cases
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved = set
            .resolved(&record.id)
            .expect("bundled adapter package resolves");
        let placement = resolved
            .placement
            .as_ref()
            .expect("bundled adapter package declares placement data");
        let map = DestinationMap::from_spec(placement);
        for kind in [
            TargetKind::MODLOADER,
            TargetKind::CLEO,
            TargetKind::CLEO_TEXT,
            TargetKind::CLEO_PLUGIN,
            TargetKind::CLEO_MODULES,
            TargetKind::CLEO_SAVES,
            TargetKind::ASI,
            TargetKind::SCRIPTS,
            TargetKind::BOOTSTRAP,
            TargetKind::DIRECT_MANAGED,
        ]
        {
            assert_eq!(
                map.target_root(&kind, &root, "pkg"),
                adapter.target_root(&kind, &root, "pkg"),
                "{} placement for {kind}",
                adapter.as_str()
            );
        }
        assert_eq!(
            map.overlay_target(&root, overlay_source),
            adapter.overlay_target(&root, overlay_source),
            "{} overlay for {overlay_source}",
            adapter.as_str()
        );
    }
}

#[test]
fn bundled_saves_data_matches_the_compiled_strategy()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let names = [
        "slot1.bbsave",
        "sr3save_00.sr3s_pc",
        "sr3save_01.sr3s",
        "SGTA400",
        "SGTA50001",
        "GTASAsf2.b",
        "notes.txt",
    ];
    for adapter in [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter))
                )
            })
            .expect("bundled adapter package is loaded");
        let resolved = set
            .resolved(&record.id)
            .expect("bundled adapter package resolves");
        let spec = resolved
            .saves
            .as_ref()
            .expect("bundled adapter package declares saves data");
        for name in names
        {
            assert_eq!(
                spec.matches_file_name(name),
                adapter.is_save_file_name(name),
                "{} save classification for {name}",
                adapter.as_str()
            );
        }
        let compiled = adapter.save_locations();
        let compiled_documents: Vec<Vec<String>> = compiled
            .documents_folders
            .iter()
            .map(|folder| folder.iter().map(|segment| (*segment).to_string()).collect())
            .collect();
        assert_eq!(spec.documents_folders, compiled_documents);
        assert_eq!(
            spec.local_app_data_folder.as_ref(),
            compiled
                .local_app_data_folder
                .map(|folder| folder.iter().map(|segment| (*segment).to_string()).collect::<Vec<_>>())
                .as_ref()
        );
        assert_eq!(spec.steam_app_id.as_deref(), compiled.steam_app_id);
    }
}

#[test]
fn conflict_selection_is_authoritative()
{
    for adapter in SAMPLE_ADAPTERS
    {
        let selected = adapter.strategy_selection().conflict;
        let strategy = adapter.conflict_strategy();
        assert_eq!(strategy.id(), selected, "{}", adapter.as_str());
        assert_eq!(strategy.merges_game_resources(), adapter == GameAdapterId::GtaSa);
    }
    for strategy in ConflictStrategy::ALL
    {
        assert_eq!(ConflictStrategy::from_id(strategy.id()), Some(strategy));
    }
    assert!(GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/Mod/data/handling.cfg"));
    assert!(!GameAdapterId::GtaIv.has_game_resource_file_merge("modloader/Mod/data/handling.cfg"));
}

#[test]
fn launch_selection_is_authoritative()
{
    for adapter in SAMPLE_ADAPTERS
    {
        assert_eq!(
            adapter.launch_strategy().id(),
            adapter.strategy_selection().launch,
            "{}",
            adapter.as_str()
        );
    }
    for strategy in LaunchStrategy::ALL
    {
        assert_eq!(LaunchStrategy::from_id(strategy.id()), Some(strategy));
    }
}

#[test]
fn deployment_selection_is_authoritative()
{
    for adapter in SAMPLE_ADAPTERS
    {
        let strategy = adapter.deployment_strategy();
        assert_eq!(
            strategy.id(),
            adapter.strategy_selection().deployment,
            "{}",
            adapter.as_str()
        );
        assert!(strategy.supports_copy_materialization());
    }
    for strategy in DeploymentStrategy::ALL
    {
        assert_eq!(DeploymentStrategy::from_id(strategy.id()), Some(strategy));
    }
}

#[test]
fn bootstrap_is_an_adapter_strategy()
{
    assert_eq!(GameAdapterId::GtaIv.bootstrap_kind(), BootstrapKind::GtaIv);
    assert_eq!(GameAdapterId::GtaV.bootstrap_kind(), BootstrapKind::GtaV);
    assert_eq!(
        GameAdapterId::SaintsRow2.bootstrap_kind(),
        BootstrapKind::SaintsRow
    );
    assert_eq!(GameAdapterId::GtaSa.bootstrap_kind(), BootstrapKind::GtaSa);
    assert_eq!(
        GameAdapterId::SaintsRow2.runtime_executable(),
        Some("SR2_pc.exe")
    );
    assert_eq!(GameAdapterId::GtaV.runtime_executable(), None);
    let sr2 = GameAdapterId::SaintsRow2.runtime_checks();
    assert_eq!(sr2.len(), SR2_CHECK_COUNT);
    let sr2_first = sr2.first().expect("a Saints Row 2 runtime check");
    assert_eq!(sr2_first.id, "juiced");
    assert!(sr2_first.directory);
    assert!(!sr2.get(THIRD_CHECK_INDEX).expect("a third Saints Row 2 runtime check").directory);
    assert!(
        GameAdapterId::SaintsRow3
            .runtime_checks()
            .first()
            .expect("a Saints Row 3 runtime check")
            .required
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.large_address_aware_executables().len(),
        LAA_EXECUTABLE_COUNT
    );
    assert_eq!(
        GameAdapterId::SaintsRow2.large_address_aware_id("SR2_pc.exe"),
        "laa"
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.large_address_aware_id("SaintsRowTheThird_DX11.exe"),
        "laa-saintsrowthethird_dx11"
    );
    for adapter in SAMPLE_ADAPTERS
    {
        assert_eq!(
            adapter.bootstrap_kind().id(),
            adapter.strategy_selection().bootstrap,
            "{} runs the bootstrap strategy it reports",
            adapter.as_str()
        );
    }
    for kind in BootstrapKind::ALL
    {
        assert_eq!(BootstrapKind::from_id(kind.id()), Some(kind));
    }
}

#[test]
fn adoption_is_an_adapter_strategy()
{
    assert_eq!(
        GameAdapterId::GtaIv.adopt_style(),
        AdoptStyle::Loose(&["plugins", "scripts"])
    );
    assert_eq!(
        GameAdapterId::GtaV.adopt_style(),
        AdoptStyle::Loose(&["mods", "scripts", "lml", "plugins"])
    );
    assert_eq!(
        GameAdapterId::SaintsRow2.adopt_style(),
        AdoptStyle::SaintsRow
    );
    assert_eq!(GameAdapterId::GtaSa.adopt_style(), AdoptStyle::ModLoader);
    assert_eq!(
        GameAdapterId::GtaIv.adopt_bootstrap_items().first(),
        Some(&("GTAIV.exe", "GTAIV.exe"))
    );
    assert!(GameAdapterId::GtaSa.adopt_bootstrap_items().is_empty());
    assert!(GameAdapterId::GtaV.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow2.has_adopt_identity_roots());
    // SR3 adopts the same `Mods/<name>` folders as SR2; it has no ModLoader.
    assert!(GameAdapterId::SaintsRow3.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow3Remastered.has_adopt_identity_roots());
    assert!(!GameAdapterId::GtaSa.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow2.is_runtime_patch_folder("JUICED - Patch 1.9"));
    assert!(!GameAdapterId::SaintsRow2.is_runtime_patch_folder("MyMod"));
    assert!(!GameAdapterId::SaintsRow3.is_runtime_patch_folder("JUICED - Patch 1.9"));
}

#[test]
fn catalog_and_patcher_rules_are_adapter_strategies()
{
    assert!(GameAdapterId::GtaSa.has_sa_compatibility_catalog_use());
    assert!(!GameAdapterId::GtaIv.has_sa_compatibility_catalog_use());
    assert!(!GameAdapterId::SaintsRow2.has_sa_compatibility_catalog_use());
    assert!(GameAdapterId::SaintsRow2.has_patcher_requirement());
    assert!(!GameAdapterId::SaintsRow3.has_patcher_requirement());
    assert!(!GameAdapterId::GtaSa.has_patcher_requirement());
}

#[test]
fn unknown_folder_placement_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
        Some(root.join("menyooStuff"))
    );
    assert_eq!(
        GameAdapterId::GtaIv.unknown_folder_target(&root, "Some Mod/Main", SourceShape::Folder),
        Some(root.join("Some Mod/Main"))
    );
    assert_eq!(
        GameAdapterId::GtaSa.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
        None
    );
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::File),
        None
    );
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, ".", SourceShape::Folder),
        None
    );
}

#[test]
fn saves_selection_is_authoritative()
{
    for adapter in SAMPLE_ADAPTERS
    {
        let selected = adapter.strategy_selection().saves;
        let strategy = adapter.saves_strategy();
        assert_eq!(strategy.id(), selected, "{}", adapter.as_str());
        assert_eq!(adapter.save_scan_kind(), strategy.save_scan_kind());
        assert_eq!(adapter.save_snapshot_kind(), strategy.save_snapshot_kind());
        assert_eq!(
            adapter.save_locations().documents_folders,
            strategy.save_locations().documents_folders
        );
        assert_eq!(
            adapter.game_tree_user_data_folders(),
            strategy.game_tree_user_data_folders()
        );
    }
    for strategy in SavesStrategy::ALL
    {
        assert_eq!(SavesStrategy::from_id(strategy.id()), Some(strategy));
    }
    // Selecting another game's save strategy changes the scan and snapshot
    // behavior, not just the reported label.
    let gta_sa = SavesStrategy::from_id("gta-sa").expect("a registered saves strategy");
    assert_eq!(gta_sa.save_scan_kind(), SaveScanKind::Generic);
    let sr3 = SavesStrategy::from_id("saints-row-3").expect("a registered saves strategy");
    assert!(sr3.save_scan_kind().matches_file_name("sr3save_01.sr3s"));
    assert_eq!(sr3.save_snapshot_kind(), SaveSnapshotKind::SaintsRow3);
    assert_ne!(sr3.save_snapshot_kind(), gta_sa.save_snapshot_kind());
    assert_eq!(
        SavesStrategy::SaintsRow2.id(),
        "saints-row-2",
        "Saints Row games select distinct save strategies"
    );
}

#[test]
fn save_locations_and_scans_are_adapter_strategies()
{
    let iv = GameAdapterId::GtaIv.save_locations();
    assert_eq!(iv.documents_folders.len(), DOCUMENT_FOLDER_COUNT);
    assert_eq!(
        iv.documents_folders.get(1).copied(),
        Some(["Rockstar Games", "EFLC"].as_slice())
    );
    assert!(GameAdapterId::GtaIv.is_save_folder_preferring_eflc(Some("eflc")));
    assert!(!GameAdapterId::GtaV.is_save_folder_preferring_eflc(Some("eflc")));
    let sr2 = GameAdapterId::SaintsRow2.save_locations();
    assert_eq!(
        sr2.local_app_data_folder.map(|folder| folder.join("/")),
        Some("THQ/Saints Row 2".to_string())
    );
    assert_eq!(
        GameAdapterId::GtaIv.save_scan_kind(),
        SaveScanKind::Star("sgta4")
    );
    assert_eq!(
        GameAdapterId::GtaV.save_scan_kind(),
        SaveScanKind::Star("sgta5")
    );
    assert_eq!(
        GameAdapterId::SaintsRow3Remastered.save_scan_kind(),
        SaveScanKind::SaintsRow3
    );
    assert_eq!(GameAdapterId::GtaSa.save_scan_kind(), SaveScanKind::Generic);
    assert_eq!(
        GameAdapterId::SaintsRow2.save_snapshot_kind(),
        SaveSnapshotKind::SaintsRow2
    );
    assert_eq!(
        GameAdapterId::SaintsRow3Remastered.save_snapshot_kind(),
        SaveSnapshotKind::SaintsRow3
    );
    assert_eq!(
        GameAdapterId::GtaIv.save_snapshot_kind(),
        SaveSnapshotKind::RockstarProfile
    );
    assert_eq!(
        GameAdapterId::GtaV.save_snapshot_kind(),
        SaveSnapshotKind::RockstarProfile
    );
    assert_eq!(
        GameAdapterId::GtaSa.save_snapshot_kind(),
        SaveSnapshotKind::Generic
    );
}

#[test]
fn sa_vocabulary_rule_is_an_adapter_strategy()
{
    assert!(!GameAdapterId::GtaSa.is_game_directories_below_root_only());
    assert!(!GameAdapterId::SaintsRow2.is_game_directories_below_root_only());
    assert!(GameAdapterId::GtaIv.is_game_directories_below_root_only());
    assert!(GameAdapterId::GtaV.is_game_directories_below_root_only());
}
