//! Tests that each per-game strategy (placement, content rules, runtime logs, bootstrap, adoption, catalog, saves) answers for every adapter.

use super::*;

fn bundled_packages() -> crate::capabilities::package_store::PackageSet
{
    let roots = crate::capabilities::package_store::PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    return crate::capabilities::package_store::load_packages(&roots)
        .expect("load bundled packages");
}

fn bundled_package(
    set: &crate::capabilities::package_store::PackageSet,
    adapter: GameAdapterId,
) -> crate::capabilities::package_store::LoadedPackage
{
    return set
        .resolved(adapter.as_str())
        .expect("bundled adapter package resolves");
}

/// Fixture values: the adapter tables under judgment are what these name.
pub(super) const DOCUMENT_FOLDER_COUNT: usize = 2;

fn package_save_spec(
    set: &crate::capabilities::package_store::PackageSet,
    adapter: GameAdapterId,
) -> crate::prelude::SaveSpec
{
    return bundled_package(set, adapter)
        .saves
        .expect("bundled adapter package declares saves data");
}

#[test]
fn asset_families_are_evidence_scoped_per_adapter()
{
    let set = bundled_packages();
    let family = |adapter: GameAdapterId, extension: &str| -> Option<String> {
        let package = bundled_package(&set, adapter);
        let spec = package.compatibility.as_ref().expect("compatibility data");
        let lower = extension.to_ascii_lowercase();
        return spec
            .content
            .asset_families
            .iter()
            .find(|family| family.extensions.iter().any(|known| known == &lower))
            .map(|family| family.family.clone());
    };
    assert_eq!(family(GameAdapterId::GtaSa, "TXD").as_deref(), Some("texture"));
    assert_eq!(family(GameAdapterId::GtaSa, "dff").as_deref(), Some("model"));
    assert_eq!(family(GameAdapterId::GtaIv, "wtd").as_deref(), Some("texture"));
    assert_eq!(family(GameAdapterId::GtaIv, "wdr").as_deref(), Some("model"));
    assert_eq!(family(GameAdapterId::GtaV, "ytd").as_deref(), Some("texture"));
    assert_eq!(family(GameAdapterId::GtaV, "ydr").as_deref(), Some("model"));
    assert_eq!(family(GameAdapterId::GtaSa, "ini"), None);
    assert_eq!(family(GameAdapterId::SaintsRow2, "txd"), None);
    assert_eq!(family(GameAdapterId::SaintsRow3, "xtbl"), None);
}

#[test]
fn save_and_user_data_file_names_are_adapter_specific()
{
    let set = bundled_packages();
    let is_save = |adapter: GameAdapterId, name: &str| {
        return package_save_spec(&set, adapter).matches_file_name(name);
    };
    let is_user_data = |adapter: GameAdapterId, name: &str| {
        if is_save(adapter, name)
        {
            return true;
        }
        let package = bundled_package(&set, adapter);
        let spec = package.compatibility.as_ref().expect("compatibility data");
        let lower = name.to_ascii_lowercase();
        return spec.content.user_data_suffixes.iter().any(|suffix| lower.ends_with(suffix))
            || spec.content.user_data_names.iter().any(|known| known == &lower)
            || spec.content.user_data_prefixes.iter().any(|prefix| lower.starts_with(prefix));
    };
    assert!(is_user_data(GameAdapterId::GtaSa, "GTASAsf2.b"));
    assert!(is_user_data(GameAdapterId::GtaSa, "gta_sa.set"));
    assert!(is_user_data(GameAdapterId::GtaSa, "CINFO.BIN"));
    assert!(is_user_data(GameAdapterId::GtaSa, "stream.ini"));
    assert!(!is_user_data(GameAdapterId::GtaSa, "data/handling.cfg"));
    assert!(is_user_data(GameAdapterId::SaintsRow3, "sr3save_02.sr3s_pc"));
    assert!(is_user_data(GameAdapterId::SaintsRow3, "sr3save_02.sr3s"));
    assert!(is_save(GameAdapterId::SaintsRow3Remastered, "sr3save_02.sr3s"));
    // Only GTA SA has the extra profile files today.
    assert!(!is_user_data(GameAdapterId::GtaV, "cinfo.bin"));
}

#[test]
fn every_save_path_uses_one_classification_predicate()
{
    let set = bundled_packages();
    let spec_for = |adapter: GameAdapterId| return package_save_spec(&set, adapter);
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(!spec_for(adapter).matches_file_name("notes.txt"));
    }
    let sa = spec_for(GameAdapterId::GtaSa);
    assert!(sa.matches_file_name("GTASAsf1.b"));
    assert_eq!(sa.slot_for_file_name("GTASAsf2.b"), Some(2));
    assert!(!sa.matches_file_name("SGTA400"));
    let iv = spec_for(GameAdapterId::GtaIv);
    assert!(iv.matches_file_name("SGTA407"));
    assert_eq!(iv.slot_for_file_name("SGTA407"), Some(7));
    assert!(!iv.matches_file_name("GTASAsf1.b"));
    let v = spec_for(GameAdapterId::GtaV);
    assert!(v.matches_file_name("SGTA50015"));
    assert_eq!(v.slot_for_file_name("SGTA50015"), Some(15));
    assert!(spec_for(GameAdapterId::SaintsRow2).matches_file_name("slot1.bbsave"));
    for adapter in [GameAdapterId::SaintsRow3, GameAdapterId::SaintsRow3Remastered]
    {
        let spec = spec_for(adapter);
        assert!(spec.matches_file_name("sr3save_01.sr3s_pc"));
        assert!(spec.matches_file_name("sr3save_01.sr3s"));
        assert_eq!(spec.slot_for_file_name("sr3save_01.sr3s"), None);
    }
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
fn every_adapter_answers_the_policy_surface()
{
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(!adapter.as_str().is_empty());
        assert!(!adapter.display_name().is_empty());
        assert!(
            !adapter.placement_rules().is_empty(),
            "{} has no placement guidance",
            adapter.as_str()
        );
        let saves = package_save_spec(&set, adapter);
        assert!(
            !saves.documents_folders.is_empty()
                || saves.steam_app_id.is_some()
                || saves.local_app_data_folder.is_some(),
            "{} declares no save location",
            adapter.as_str()
        );
    }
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
fn bundled_placement_readme_paths_resolve_from_package_data()
{
    use crate::capabilities::package_store::{PackageRoots, load_packages};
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
            "data/handling.cfg",
        ),
        (GameAdapterId::GtaIv, "GTAIV\\common\\data\\handling.dat", "common/data/handling.dat"),
        (GameAdapterId::GtaV, "GTAV\\update\\x64\\dlcpacks\\pack", "update/x64/dlcpacks/pack"),
        (GameAdapterId::SaintsRow2, "mods\\MyMod\\x.xtbl", "mods/MyMod/x.xtbl"),
        (GameAdapterId::SaintsRow3, "mods\\MyMod\\x.xtbl", "mods/MyMod/x.xtbl"),
        (
            GameAdapterId::SaintsRow3Remastered,
            "mods\\MyMod\\x.xtbl",
            "mods/MyMod/x.xtbl",
        ),
    ];
    for (adapter, line, expected) in cases
    {
        let package = set.resolved(adapter.as_str()).expect("bundled adapter package resolves");
        let placement = package
            .placement
            .as_ref()
            .expect("bundled adapter package declares placement data");
        let map = DestinationMap::from_spec(placement);
        assert_eq!(
            map.readme_path_target(&root, line),
            Some(root.join(expected)),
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
        if adapter == GameAdapterId::SaintsRow2
        {
            assert_eq!(spec.runtime_patch_names, vec!["juiced".to_string()]);
            assert_eq!(
                spec.runtime_patch_prefixes,
                vec!["juiced -".to_string(), "juiced-".to_string()]
            );
        }
    }
}

#[test]
fn bundled_readme_loader_vocabulary_comes_from_package_data()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in SAMPLE_ADAPTERS
    {
        let package = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package)
                    if package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter) =>
                {
                    Some(package)
                }
                _ => None,
            })
            .expect("bundled adapter package");
        let spec = package.readme.as_ref();
        if adapter == GameAdapterId::GtaSa
        {
            let spec = spec.expect("GTA SA package declares readme vocabulary");
            assert!(spec.loader_names.iter().any(|name| name == "modloader"));
            assert!(spec
                .loader_veto_phrases
                .iter()
                .any(|phrase| phrase == "not compatible with modloader"));
            assert!(spec
                .loader_free_phrases
                .iter()
                .any(|phrase| phrase == "without modloader"));
        }
        else
        {
            assert!(
                spec.is_none_or(|spec| {
                    spec.loader_names.is_empty()
                        && spec.loader_veto_phrases.is_empty()
                        && spec.loader_free_phrases.is_empty()
                }),
                "{} declares no loader readme vocabulary",
                adapter.as_str()
            );
        }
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
fn bundled_compatibility_rules_declare_expected_payload_and_content_policy()
{
    let set = bundled_packages();
    let compatibility = |adapter: GameAdapterId| {
        return bundled_package(&set, adapter)
            .compatibility
            .expect("bundled adapter package declares compatibility data");
    };
    let manual_tool = |spec: &crate::capabilities::package_store::CompatibilitySpec,
                       extension: &str| -> Option<String> {
        return spec
            .manual_payloads
            .iter()
            .find(|rule| rule.extensions.iter().any(|known| known == extension))
            .map(|rule| rule.tool.clone());
    };
    for adapter in [GameAdapterId::GtaSa, GameAdapterId::GtaIv, GameAdapterId::GtaV]
    {
        let spec = compatibility(adapter);
        assert_eq!(manual_tool(&spec, "img").as_deref(), Some("OpenIV"), "{} img", adapter.as_str());
        assert_eq!(manual_tool(&spec, "oiv").as_deref(), Some("OpenIV"), "{} oiv", adapter.as_str());
        assert_eq!(
            manual_tool(&spec, "vcdiff").as_deref(),
            Some("xdelta3-compatible patcher"),
            "{} vcdiff",
            adapter.as_str()
        );
        assert!(spec
            .installer_package_extensions
            .iter()
            .any(|extension| extension == "oiv"));
        for extension in ["oiv", "vcdiff", "xdelta"]
        {
            assert!(
                spec.tool_step_extensions.iter().any(|known| known == extension),
                "{} tool step .{extension}",
                adapter.as_str()
            );
        }
    }
    for adapter in [
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ]
    {
        let spec = compatibility(adapter);
        assert_eq!(
            manual_tool(&spec, "vcdiff").as_deref(),
            Some("xdelta3-compatible patcher"),
            "{} vcdiff",
            adapter.as_str()
        );
        assert_eq!(manual_tool(&spec, "img"), None);
        assert!(!spec
            .installer_package_extensions
            .iter()
            .any(|extension| extension == "oiv"));
        assert!(spec.tool_step_extensions.iter().any(|known| known == "vcdiff"));
        assert!(!spec.tool_step_extensions.iter().any(|known| known == "oiv"));
    }

    let sa = compatibility(GameAdapterId::GtaSa);
    assert_eq!(
        sa.content.modloader_overlay_folders,
        vec!["models", "data", "text", "anim", "audio"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert_eq!(sa.content.loose_overlay_folder, None);
    assert!(sa.content.loose_game_folders.is_empty());
    assert!(!sa.content.game_directories_below_root_only);
    assert!(!sa.content.scripts_folder_root);
    assert!(!sa.content.mods_folder_mod_root);
    assert!(!sa.content.add_on_delivery_support);
    assert!(!sa.content.is_64_bit);
    assert!(sa.content.variant_folders.is_empty());
    assert!(sa.content.loose_extensions.is_empty());

    let iv = compatibility(GameAdapterId::GtaIv);
    assert_eq!(iv.content.loose_overlay_folder.as_deref(), Some("update"));
    assert_eq!(iv.content.loose_game_folders, vec!["pc/textures".to_string()]);
    assert!(iv.content.game_directories_below_root_only);
    assert!(iv.content.scripts_folder_root);
    assert_eq!(
        iv.content.variant_folders,
        vec!["iv", "eflc", "tbogt", "tlad"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );

    let v = compatibility(GameAdapterId::GtaV);
    assert_eq!(v.content.loose_overlay_folder.as_deref(), Some("lml"));
    assert!(v.content.loose_game_folders.is_empty());
    assert!(v.content.game_directories_below_root_only);
    assert!(v.content.scripts_folder_root);
    assert!(v.content.add_on_delivery_support);
    assert!(v.content.is_64_bit);
    assert_eq!(
        v.content.variant_folders,
        vec!["legacy", "enhanced"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );

    let sr2 = compatibility(GameAdapterId::SaintsRow2);
    assert!(sr2.content.mods_folder_mod_root);
    assert!(sr2.content.loose_extensions.is_empty());
    assert!(sr2.addon_packs.is_none());
    let sr3 = compatibility(GameAdapterId::SaintsRow3);
    assert!(sr3.content.mods_folder_mod_root);
    assert_eq!(
        sr3.content.loose_extensions,
        vec!["xtbl", "str2_pc", "asm_pc", "crc"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    let remastered = compatibility(GameAdapterId::SaintsRow3Remastered);
    assert!(remastered.content.mods_folder_mod_root);
    assert!(remastered.content.is_64_bit);

    let addon = v.addon_packs.as_ref().expect("GTA V add-on pack data");
    assert_eq!(addon.official_folder, "update/x64/dlcpacks");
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
            metadata.modloader_runtime.unwrap_or(false),
            adapter == GameAdapterId::GtaSa,
            "{} modloader runtime mechanics",
            adapter.as_str()
        );
        assert_eq!(
            metadata.online_services,
            Some(adapter != GameAdapterId::GtaSa),
            "{} online services",
            adapter.as_str()
        );
        let expected_offline = if adapter == GameAdapterId::GtaV
        {
            vec!["-scofflineonly".to_string()]
        }
        else
        {
            Vec::new()
        };
        assert_eq!(
            metadata.offline_launch_args,
            expected_offline,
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
fn bundled_bootstrap_data_declares_each_saints_row_layout()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let spec_for = |adapter: GameAdapterId| {
        return set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package)
                    if package.is_compiled_adapter() && package.game == GameId::from_adapter(adapter) =>
                {
                    package.bootstrap.clone()
                }
                _ => None,
            })
            .expect("bundled adapter package declares bootstrap data");
    };
    let sr2 = spec_for(GameAdapterId::SaintsRow2);
    assert!(sr2
        .checks
        .iter()
        .any(|check| check.id == "exe" && check.path == "SR2_pc.exe" && check.required));
    assert!(sr2
        .checks
        .iter()
        .any(|check| check.id == "juiced" && check.directory && !check.required));
    assert!(sr2
        .large_address_aware
        .iter()
        .any(|check| check.path == "SR2_pc.exe" && check.id == "laa"));
    let sr3 = spec_for(GameAdapterId::SaintsRow3);
    assert!(sr3
        .checks
        .iter()
        .any(|check| check.id == "packfiles" && check.path == "packfiles/pc" && check.required));
    assert_eq!(sr3.large_address_aware.len(), 2);
    assert!(sr3
        .large_address_aware
        .iter()
        .any(|check| check.path == "SaintsRowTheThird_DX11.exe"));
    let remastered = spec_for(GameAdapterId::SaintsRow3Remastered);
    assert!(remastered
        .checks
        .iter()
        .any(|check| check.id == "exe" && check.path == "SRTTR.exe" && check.required));
    assert!(remastered
        .checks
        .iter()
        .any(|check| check.id == "cache" && check.directory && check.required));
    assert!(remastered
        .checks
        .iter()
        .any(|check| check.id == "videos" && check.directory && !check.required));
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
    let set = bundled_packages();
    let cases = [
        (GameAdapterId::GtaSa, "gta-sa"),
        (GameAdapterId::GtaIv, "gta-iv"),
        (GameAdapterId::GtaV, "gta-v"),
        (GameAdapterId::SaintsRow2, "saints-row-2"),
        (GameAdapterId::SaintsRow3, "saints-row-3"),
        (GameAdapterId::SaintsRow3Remastered, "saints-row-3-remastered"),
    ];
    for (adapter, expected) in cases
    {
        let package = bundled_package(&set, adapter);
        let metadata = package.metadata.as_ref().expect("bundled package metadata");
        let strategies = metadata.strategies.as_ref().expect("bundled package strategies");
        assert_eq!(strategies.saves, expected, "{}", adapter.as_str());
    }
}

#[test]
fn save_locations_and_scans_are_adapter_strategies()
{
    let set = bundled_packages();
    let spec_for = |adapter: GameAdapterId| return package_save_spec(&set, adapter);
    let iv = spec_for(GameAdapterId::GtaIv);
    assert_eq!(iv.documents_folders.len(), DOCUMENT_FOLDER_COUNT);
    assert!(iv
        .documents_folders
        .get(1)
        .is_some_and(|folder| folder == &vec!["Rockstar Games".to_string(), "EFLC".to_string()]));
    assert!(iv
        .variant_documents_folders
        .iter()
        .any(|(variant, _)| variant == "eflc"));
    assert!(iv.snapshot_directories.iter().any(|directory| directory == "profiles"));
    assert!(iv.digit_prefixes.iter().any(|prefix| prefix == "sgta4"));
    let v = spec_for(GameAdapterId::GtaV);
    assert!(v
        .variant_documents_folders
        .iter()
        .any(|(variant, _)| variant == "gtav-enhanced"));
    assert!(!v
        .variant_documents_folders
        .iter()
        .any(|(variant, _)| variant == "eflc"));
    assert!(v.snapshot_directories.iter().any(|directory| directory == "profiles"));
    assert!(v.digit_prefixes.iter().any(|prefix| prefix == "sgta5"));
    let sr2 = spec_for(GameAdapterId::SaintsRow2);
    assert_eq!(
        sr2.local_app_data_folder.as_deref(),
        Some(["THQ".to_string(), "Saints Row 2".to_string()].as_slice())
    );
    assert!(sr2.suffixes.iter().any(|suffix| suffix == ".bbsave"));
    assert!(sr2.snapshot_extra_files.iter().any(|file| file == "profile.dat"));
    for adapter in [GameAdapterId::SaintsRow3, GameAdapterId::SaintsRow3Remastered]
    {
        let spec = spec_for(adapter);
        assert!(spec.suffixes.iter().any(|suffix| suffix == ".sr3s_pc"));
        assert!(spec.suffixes.iter().any(|suffix| suffix == ".sr3s"));
    }
    let sa = spec_for(GameAdapterId::GtaSa);
    assert!(sa
        .digit_prefix_suffixes
        .iter()
        .any(|(prefix, suffix)| prefix == "gtasasf" && suffix == ".b"));
    assert!(sa.snapshot_extra_files.iter().any(|file| file == "gta_sa.set"));
}
