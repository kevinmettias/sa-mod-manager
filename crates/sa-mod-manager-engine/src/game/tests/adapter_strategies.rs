//! Tests that each per-game strategy (placement, content rules, runtime logs, bootstrap, adoption, catalog, saves) answers for every adapter.

use super::*;
use crate::test_support::recognised_save;

fn bundled_packages() -> crate::capabilities::package_store::PackageSet
{
    let roots = crate::capabilities::package_store::PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: crate::test_support::repository_root().join("packages"),
    };
    return crate::capabilities::package_store::load_packages(&roots)
        .expect("load bundled packages");
}

fn bundled_package(
    set: &crate::capabilities::package_store::PackageSet,
    adapter: &str,
) -> crate::capabilities::package_store::LoadedPackage
{
    return set
        .resolved(adapter)
        .expect("bundled adapter package resolves");
}

/// Fixture values: the adapter tables under judgment are what these name.
pub(super) const DOCUMENT_FOLDER_COUNT: usize = 2;

fn package_save_spec(
    set: &crate::capabilities::package_store::PackageSet,
    adapter: &str,
) -> crate::prelude::SaveSpec
{
    return bundled_package(set, adapter)
        .saves
        .expect("bundled adapter package declares saves data");
}

fn game_id(adapter: &str) -> GameId
{
    return GameId::parse(adapter).expect("game id");
}

fn kind(key: &str) -> TargetKind
{
    return TargetKind::custom(DestinationId::parse(key).expect("destination id"));
}

#[test]
fn the_common_files_of_every_shipped_game_have_a_kind()
{
    let set = bundled_packages();
    let kind = |adapter: &str, target: &str| -> String {
        let rules = set.content_category_rules(Some(&bundled_package(&set, adapter)));
        let rule = rules.iter().find(|rule| return rule.matches("direct", target)).expect("the fallback takes what is left");
        return rule.id.to_string();
    };
    for (adapter, target, expected) in [
        ("saints-row-2", "mods/vehicles.xtbl", "tables"),
        ("saints-row-2", "mods/shaders/aoprepass0_vso_pc.fxo_pc", "shaders"),
        ("saints-row-2", "mods/bike_dirt01.cvtf", "models"),
        ("saints-row-2", "mods/juiced_de.le_strings", "text"),
        ("saints-row-2", "patch.vpp_pc", "archives"),
        ("saints-row-2", "juiced.ini", "settings"),
        ("gta-iv", "update/common/shaders/win32_30/cascadegen.fxc", "shaders"),
        ("gta-iv", "update/pc/textures/buttons_360.wtd", "textures"),
        ("gta-iv", "update/pc/data/maps/brook_s2.wpl", "placement"),
        ("gta-iv", "update/pc/audio/config/eflc_speech.dat", "audio"),
        ("gta-v", "mods/update/update.rpf", "archives"),
        ("gta-sa", "data/handling.cfg", "data"),
        ("gta-sa", "readme.txt", "notes"),
        ("gta-sa", "cleo/run.cs", "cleo"),
        ("gta-sa", "unknown.xyz", "other"),
    ]
    {
        assert_eq!(kind(adapter, target), expected, "{adapter}: {target}");
    }
}

#[test]
fn asset_families_are_evidence_scoped_per_adapter()
{
    let set = bundled_packages();
    let family = |adapter: &str, extension: &str| -> Option<String> {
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
    assert_eq!(family(ADAPTER_SA, "TXD").as_deref(), Some("texture"));
    assert_eq!(family(ADAPTER_SA, "dff").as_deref(), Some("model"));
    assert_eq!(family(ADAPTER_IV, "wtd").as_deref(), Some("texture"));
    assert_eq!(family(ADAPTER_IV, "wdr").as_deref(), Some("model"));
    assert_eq!(family(ADAPTER_V, "ytd").as_deref(), Some("texture"));
    assert_eq!(family(ADAPTER_V, "ydr").as_deref(), Some("model"));
    assert_eq!(family(ADAPTER_SA, "ini"), None);
    assert_eq!(family(ADAPTER_ROW_2, "txd"), None);
    assert_eq!(family(ADAPTER_ROW_3, "xtbl"), None);
}

#[test]
fn save_and_user_data_file_names_are_adapter_specific()
{
    let set = bundled_packages();
    let is_save = |adapter: &str, name: &str| {
        return recognised_save(&package_save_spec(&set, adapter), name).is_some();
    };
    let is_user_data = |adapter: &str, name: &str| {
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
    assert!(is_user_data(ADAPTER_SA, "GTASAsf2.b"));
    assert!(is_user_data(ADAPTER_SA, "gta_sa.set"));
    assert!(is_user_data(ADAPTER_SA, "CINFO.BIN"));
    assert!(is_user_data(ADAPTER_SA, "stream.ini"));
    assert!(!is_user_data(ADAPTER_SA, "data/handling.cfg"));
    assert!(is_user_data(ADAPTER_ROW_3, "sr3save_02.sr3s_pc"));
    assert!(is_user_data(ADAPTER_ROW_3, "sr3save_02.sr3s"));
    assert!(is_save(ADAPTER_ROW_3_REMASTERED, "sr3save_02.sr3s"));
    // Only GTA SA has the extra profile files today.
    assert!(!is_user_data(ADAPTER_V, "cinfo.bin"));
}

#[test]
fn every_save_path_uses_one_classification_predicate()
{
    let set = bundled_packages();
    let spec_for = |adapter: &str| return package_save_spec(&set, adapter);
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(recognised_save(&spec_for(adapter), "notes.txt").is_none());
    }
    let sa = spec_for(ADAPTER_SA);
    assert!(recognised_save(&sa, "GTASAsf1.b").is_some());
    assert_eq!(recognised_save(&sa, "GTASAsf2.b").and_then(|save| return save.slot), Some(2));
    assert!(recognised_save(&sa, "SGTA400").is_none());
    let iv = spec_for(ADAPTER_IV);
    assert!(recognised_save(&iv, "SGTA407").is_some());
    assert_eq!(recognised_save(&iv, "SGTA407").and_then(|save| return save.slot), Some(7));
    assert!(recognised_save(&iv, "GTASAsf1.b").is_none());
    let v = spec_for(ADAPTER_V);
    assert!(recognised_save(&v, "SGTA50015").is_some());
    assert_eq!(recognised_save(&v, "SGTA50015").and_then(|save| return save.slot), Some(15));
    assert!(recognised_save(&spec_for(ADAPTER_ROW_2), "slot1.bbsave").is_some());
    for adapter in [ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED]
    {
        let spec = spec_for(adapter);
        assert!(recognised_save(&spec, "sr3save_01.sr3s_pc").is_some());
        assert!(recognised_save(&spec, "sr3save_01.sr3s").is_some());
        assert_eq!(recognised_save(&spec, "sr3save_01.sr3s").and_then(|save| return save.slot), None);
    }
}

/// The adapter ids the policy surface must answer for.
pub(super) const SAMPLE_ADAPTERS: [&'static str; 6] = [
    ADAPTER_SA,
    ADAPTER_IV,
    ADAPTER_V,
    ADAPTER_ROW_2,
    ADAPTER_ROW_3,
    ADAPTER_ROW_3_REMASTERED,
];

#[test]
fn target_placement_is_an_adapter_strategy()
{
    let set = bundled_packages();
    let root = PathBuf::from("game");
    let map_for = |adapter: &str| {
        let package = bundled_package(&set, adapter);
        let spec = package.placement.as_ref().expect("bundled placement data");
        return DestinationMap::from_spec(spec);
    };
    assert_eq!(
        map_for(ADAPTER_IV).target_root(&kind("asi"), &root, "pkg"),
        root.join("plugins")
    );
    assert_eq!(
        map_for(ADAPTER_IV).target_root(&kind("scripts"), &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        map_for(ADAPTER_V).target_root(&kind("asi"), &root, "pkg"),
        root
    );
    assert_eq!(
        map_for(ADAPTER_V).target_root(&kind("scripts"), &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        map_for(ADAPTER_ROW_3).target_root(&kind("asi"), &root, "pkg"),
        root
    );
    assert_eq!(
        map_for(ADAPTER_SA).target_root(&kind("asi"), &root, "pkg"),
        root
    );
    assert_eq!(
        map_for(ADAPTER_SA).target_root(&kind("cleo_plugins"), &root, "pkg"),
        root.join("CLEO").join("cleo_plugins")
    );
}

#[test]
fn placement_selection_is_authoritative()
{
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        let package = bundled_package(&set, adapter);
        let placement = package
            .placement
            .as_ref()
            .expect("bundled package declares placement data");
        assert_eq!(
            placement.strategy,
            Some(PlacementStrategy::DestinationMap),
            "{} placement policy names a typed host strategy",
            adapter
        );
        let selection = crate::game::StrategySelection::for_package(&package);
        assert_eq!(selection.placement, PlacementStrategy::DestinationMap.id(), "{}", adapter);
    }
}

#[test]
fn a_package_destination_map_places_content()
{
    let spec = crate::capabilities::package_store::PlacementSpec {
        strategy: Some(PlacementStrategy::DestinationMap),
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
        root_phrases: Vec::new(),
        game_directories: vec!["data".to_string(), "scripts".to_string()],
        readme_asset_folders: vec!["data".to_string(), "models".to_string()],
        readme_targets: BTreeMap::new(),
        readme_archive_targets: Vec::new(),
        routes: BTreeMap::new(),
        destination_aliases: BTreeMap::new(),
        readme_target_roles: BTreeMap::new(),
        keep_unknown_folders: true,
        preserve_source_trees: true,
        runtime_providers: Vec::new(),
        runtime_requirements: BTreeMap::new(),
        loader_destination: None,
        apply_order: Vec::new(),
    };
    let strategy = spec.strategy.clone().expect("placement strategy");
    let map = crate::game::resolve_placement(strategy, &spec);
    let root = PathBuf::from("game");
    assert_eq!(
        map.target_root(&TargetKind::DIRECT_MANAGED, &root, "pkg"),
        root.join("mods").join("pkg")
    );
    assert_eq!(
        map.target_root(&kind("asi"), &root, "pkg"),
        root.join("plugins")
    );
    assert_eq!(
        map.target_root(&kind("scripts"), &root, "pkg"),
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
    let set = bundled_packages();
    let root = PathBuf::from("game");
    let map_for = |adapter: &str| {
        let package = bundled_package(&set, adapter);
        let spec = package.placement.as_ref().expect("bundled placement data");
        return DestinationMap::from_spec(spec);
    };
    assert_eq!(
        map_for(ADAPTER_V).overlay_target(&root, "update/update.rpf"),
        Some(root.join("update").join("update.rpf"))
    );
    assert_eq!(
        map_for(ADAPTER_ROW_3).overlay_target(&root, "Mods/MyMod/x.xtbl"),
        Some(root.join("Mods").join("MyMod").join("x.xtbl"))
    );
    assert_eq!(
        map_for(ADAPTER_ROW_3).overlay_target(&root, "optional_mod_stuff/x.xtbl"),
        None
    );
    assert_eq!(
        map_for(ADAPTER_SA).overlay_target(&root, "update/update.rpf"),
        None
    );
}

#[test]
fn every_adapter_answers_the_policy_surface()
{
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(!adapter.is_empty());
        let package = bundled_package(&set, adapter);
        let metadata = package.metadata.as_ref().expect("bundled package metadata");
        assert!(
            !metadata.placement_rules.is_empty(),
            "{} has no placement guidance",
            adapter
        );
        let saves = package_save_spec(&set, adapter);
        assert!(
            !saves.documents_folders.is_empty()
                || saves.steam_app_id.is_some()
                || saves.local_app_data_folder.is_some(),
            "{} declares no save location",
            adapter
        );
    }
}

#[test]
fn load_order_strategy_ids_resolve_and_follow_selection()
{
    use crate::game::LoadOrderStrategy;
    let set = bundled_packages();
    let cases = [
        (ADAPTER_SA, LoadOrderStrategy::FolderPriority, "profile"),
        (ADAPTER_IV, LoadOrderStrategy::Alphabetical, "alphabetical"),
        (ADAPTER_V, LoadOrderStrategy::Alphabetical, "alphabetical"),
        (ADAPTER_ROW_2, LoadOrderStrategy::None, "none"),
        (ADAPTER_ROW_3, LoadOrderStrategy::None, "none"),
        (ADAPTER_ROW_3_REMASTERED, LoadOrderStrategy::None, "none"),
    ];
    for (adapter, expected, expected_id) in cases
    {
        let package = bundled_package(&set, adapter);
        let spec = package.load_order.as_ref().expect("load-order data");
        let strategy = spec.strategy.clone();
        assert_eq!(strategy, expected, "{}", adapter);
        let selection = crate::game::StrategySelection::for_package(&package);
        assert_eq!(selection.load_order, expected_id, "{}", adapter);
        assert_eq!(strategy.id(), selection.load_order, "{}", adapter);
        assert_eq!(LoadOrderStrategy::from_id(expected_id), Some(expected), "{}", adapter);
    }
}

#[test]
fn bundled_placement_readme_paths_resolve_from_package_data()
{
    use crate::capabilities::package_store::{PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let root = PathBuf::from("game");
    let cases = [
        (
            ADAPTER_SA,
            "GTA San Andreas\\data\\handling.cfg",
            "data/handling.cfg",
        ),
        (ADAPTER_IV, "GTAIV\\common\\data\\handling.dat", "common/data/handling.dat"),
        (ADAPTER_V, "GTAV\\update\\x64\\dlcpacks\\pack", "update/x64/dlcpacks/pack"),
        (ADAPTER_ROW_2, "mods\\MyMod\\x.xtbl", "mods/MyMod/x.xtbl"),
        (ADAPTER_ROW_3, "mods\\MyMod\\x.xtbl", "mods/MyMod/x.xtbl"),
        (
            ADAPTER_ROW_3_REMASTERED,
            "mods\\MyMod\\x.xtbl",
            "mods/MyMod/x.xtbl",
        ),
    ];
    for (adapter, line, expected) in cases
    {
        let package = set.resolved(adapter).expect("bundled adapter package resolves");
        let placement = package
            .placement
            .as_ref()
            .expect("bundled adapter package declares placement data");
        let map = DestinationMap::from_spec(placement);
        assert_eq!(
            map.readme_path_target(&root, line),
            Some(root.join(expected)),
            "{} readme path for `{line}`",
            adapter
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
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let cases = [
        (ADAPTER_SA, AdoptStyle::LoaderTree, Vec::<String>::new()),
        (
            ADAPTER_IV,
            AdoptStyle::Loose,
            vec!["plugins".to_string(), "scripts".to_string()],
        ),
        (
            ADAPTER_V,
            AdoptStyle::Loose,
            vec![
                "mods".to_string(),
                "scripts".to_string(),
                "lml".to_string(),
                "plugins".to_string(),
            ],
        ),
        (ADAPTER_ROW_2, AdoptStyle::ModsTree, Vec::new()),
        (ADAPTER_ROW_3, AdoptStyle::ModsTree, Vec::new()),
        (
            ADAPTER_ROW_3_REMASTERED,
            AdoptStyle::ModsTree,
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
                PackageOutcome::Loaded(package) if (package.is_game_package() && package.game == game_id(adapter)) =>
                {
                    package.adopt.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares adopt data");
        assert_eq!(spec.style, Some(style), "{} adopt style", adapter);
        assert_eq!(spec.folders, folders, "{} adopt folders", adapter);
        if adapter == ADAPTER_ROW_2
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
        bundled: crate::test_support::repository_root().join("packages"),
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
                    if package.is_game_package() && package.game == game_id(adapter) =>
                {
                    Some(package)
                }
                _ => None,
            })
            .expect("bundled adapter package");
        let spec = package.readme.as_ref();
        if adapter == ADAPTER_SA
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
                adapter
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
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    for adapter in [
        ADAPTER_SA,
        ADAPTER_IV,
        ADAPTER_V,
        ADAPTER_ROW_2,
        ADAPTER_ROW_3,
        ADAPTER_ROW_3_REMASTERED,
    ]
    {
        let package = set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package) if (package.is_game_package() && package.game == game_id(adapter)) =>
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
            DeploymentStrategy::Copy,
            "{} deployment strategy",
            adapter
        );
        let conflicts = package
            .conflicts
            .as_ref()
            .expect("bundled package declares conflicts data");
        let expected_conflict = if adapter == ADAPTER_SA
        {
            ConflictStrategy::ResourceIdentity
        }
        else
        {
            ConflictStrategy::Path
        };
        assert_eq!(conflicts.strategy, expected_conflict, "{} conflict strategy", adapter);
        assert_eq!(
            crate::game_strategies::has_game_resource_file_merge_in_folder(
                conflicts.strategy.clone(),
                "modloader",
                "modloader/ModA/data/handling.cfg"
            ),
            adapter == ADAPTER_SA,
            "{} merge semantics",
            adapter
        );
    }
}

#[test]
fn bundled_compatibility_rules_declare_expected_payload_and_content_policy()
{
    let set = bundled_packages();
    let compatibility = |adapter: &str| {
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
    for adapter in [ADAPTER_SA, ADAPTER_IV, ADAPTER_V]
    {
        let spec = compatibility(adapter);
        assert_eq!(manual_tool(&spec, "img").as_deref(), Some("OpenIV"), "{} img", adapter);
        assert_eq!(manual_tool(&spec, "oiv").as_deref(), Some("OpenIV"), "{} oiv", adapter);
        assert_eq!(
            manual_tool(&spec, "vcdiff").as_deref(),
            Some("xdelta3-compatible patcher"),
            "{} vcdiff",
            adapter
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
                adapter
            );
        }
    }
    for adapter in [
        ADAPTER_ROW_2,
        ADAPTER_ROW_3,
        ADAPTER_ROW_3_REMASTERED,
    ]
    {
        let spec = compatibility(adapter);
        assert_eq!(
            manual_tool(&spec, "vcdiff").as_deref(),
            Some("xdelta3-compatible patcher"),
            "{} vcdiff",
            adapter
        );
        assert_eq!(manual_tool(&spec, "img"), None);
        assert!(!spec
            .installer_package_extensions
            .iter()
            .any(|extension| extension == "oiv"));
        assert!(spec.tool_step_extensions.iter().any(|known| known == "vcdiff"));
        assert!(!spec.tool_step_extensions.iter().any(|known| known == "oiv"));
    }

    let sa = compatibility(ADAPTER_SA);
    assert_eq!(
        sa.content.loader_overlay_folders,
        vec!["models", "data", "text", "anim", "audio"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert_eq!(sa.content.loose_overlay_folder, None);
    assert!(sa.content.loose_game_folders.is_empty());
    assert!(!sa.content.game_directories_below_root_only);
    assert!(sa.content.script_folders.is_empty());
    assert!(sa.content.mod_root_folders.is_empty());
    assert!(sa.content.replace_only_hint.is_none());
    assert!(!sa.content.is_64_bit);
    assert!(sa.content.variant_folders.is_empty());
    assert!(sa.content.loose_extensions.is_empty());

    let iv = compatibility(ADAPTER_IV);
    assert_eq!(iv.content.loose_overlay_folder.as_deref(), Some("update"));
    assert_eq!(iv.content.loose_game_folders, vec!["pc/textures".to_string()]);
    assert!(iv.content.game_directories_below_root_only);
    assert_eq!(iv.content.script_folders, ["scripts"]);
    assert_eq!(
        iv.content.variant_folders,
        vec!["iv", "eflc", "tbogt", "tlad"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );

    let v = compatibility(ADAPTER_V);
    assert_eq!(v.content.loose_overlay_folder.as_deref(), Some("lml"));
    assert!(v.content.loose_game_folders.is_empty());
    assert!(v.content.game_directories_below_root_only);
    assert_eq!(v.content.script_folders, ["scripts"]);
    assert!(v.content.replace_only_hint.is_some());
    assert!(v.content.is_64_bit);
    assert_eq!(
        v.content.variant_folders,
        vec!["legacy", "enhanced"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );

    let sr2 = compatibility(ADAPTER_ROW_2);
    assert_eq!(sr2.content.mod_root_folders, ["Mods"]);
    assert!(sr2.content.loose_extensions.is_empty());
    assert!(sr2.addon_packs.is_none());
    let sr3 = compatibility(ADAPTER_ROW_3);
    assert_eq!(sr3.content.mod_root_folders, ["Mods"]);
    assert_eq!(
        sr3.content.loose_extensions,
        vec!["xtbl", "str2_pc", "asm_pc", "crc"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    let remastered = compatibility(ADAPTER_ROW_3_REMASTERED);
    assert_eq!(remastered.content.mod_root_folders, ["Mods"]);
    assert!(remastered.content.is_64_bit);

    let addon = v.addon_packs.as_ref().expect("GTA V add-on pack data");
    assert_eq!(addon.official_folder, "update/x64/dlcpacks");
    assert_eq!(
        addon.message_for("addoncar"),
        "add-on DLC folder `addoncar`: copy it under mods/update/x64/dlcpacks/ (or insert `addoncar/dlc.rpf` with OpenIV), then add `<item>dlcpacks:/addoncar/</item>` to dlclist.xml with OpenIV"
    );
}

#[test]
fn bundled_discovery_data_covers_the_compiled_executables()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let mut declared: Vec<String> = Vec::new();
    for record in set.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            panic!("bundled package {} did not load: {:?}", record.id, record.outcome);
        };
        if !package.is_game_package()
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
    let mut expected: Vec<String> = [
        "gta_sa.exe",
        "gta-sa.exe",
        "gtaiv.exe",
        "eflc.exe",
        "playgtaiv.exe",
        "gta5.exe",
        "gta5_enhanced.exe",
        "playgtav.exe",
        "sr2_pc.exe",
        "sr3_pc.exe",
        "saintsrowthethird.exe",
        "saintsrowthethird_dx11.exe",
        "game_launcher.exe",
        "srttr.exe",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    expected.sort();
    expected.dedup();
    assert_eq!(
        declared, expected,
        "bundled discovery executables cover the expected game executables"
    );
}

#[test]
fn bundled_launch_data_covers_the_compiled_platform_launcher_tables()
{
    use crate::capabilities::package_store::{PackageOutcome, PackageRoots, load_packages};
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let compiled_launchers: Vec<(String, String)> = vec![
        ("launcher.exe".to_string(), r"\rockstar games\launcher\".to_string()),
        ("launcherpatcher.exe".to_string(), r"\rockstar games\launcher\".to_string()),
    ];
    let mut declared_games: Vec<String> = Vec::new();
    for adapter in [ADAPTER_IV, ADAPTER_V]
    {
        let record = set
            .records()
            .iter()
            .find(|record| {
                matches!(
                    &record.outcome,
                    PackageOutcome::Loaded(package) if (package.is_game_package() && package.game == game_id(adapter))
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
            adapter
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
            adapter
        );
    }
    let expected_games: Vec<String> = [
        "gtaiv.exe",
        "eflc.exe",
        "playgtaiv.exe",
        "gta5.exe",
        "gta5_enhanced.exe",
        "playgtav.exe",
    ]
    .into_iter()
    .map(str::to_string)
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
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let scratch = env::temp_dir().join(format!(
        "sa-mod-manager-package-metadata-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&scratch).expect("create test root");
    let cases = [
        (ADAPTER_SA, "gta_sa.exe", "GTA San Andreas", "gtasanandreas", "gtasa"),
        (ADAPTER_IV, "GTAIV.exe", "GTA IV / EFLC", "gta4", "gta4"),
        (ADAPTER_V, "GTA5.exe", "GTA V", "gta5", "gta5"),
        (ADAPTER_ROW_2, "SR2_pc.exe", "Saints Row 2", "saintsrow2", "saintsrow2"),
        (
            ADAPTER_ROW_3,
            "SaintsRowTheThird.exe",
            "Saints Row: The Third",
            "saintsrowthethird",
            "saintsrowthethird",
        ),
        (
            ADAPTER_ROW_3_REMASTERED,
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
                PackageOutcome::Loaded(package) if (package.is_game_package() && package.game == game_id(adapter)) =>
                {
                    package.metadata.as_ref()
                }
                _ => None,
            })
            .expect("bundled adapter package declares game metadata");
        assert_eq!(metadata.name.as_deref(), Some(name), "{} name", adapter);
        assert_eq!(metadata.nexus.as_deref(), Some(nexus), "{} nexus domain", adapter);
        assert_eq!(metadata.vortex.as_deref(), Some(vortex), "{} vortex bucket", adapter);
        assert_eq!(
            metadata.online_services,
            Some(adapter != ADAPTER_SA),
            "{} online services",
            adapter
        );
        let expected_offline = if adapter == ADAPTER_V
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
            adapter
        );

        let root = scratch.join(adapter);
        fs::create_dir_all(&root).expect("create game fixture");
        fs::write(root.join(exe), b"exe").expect("write executable fixture");
        assert_eq!(
            crate::workspace::default_nexus_domain(&root),
            Some(nexus.to_string()),
            "{} compiled Nexus domain",
            adapter
        );
        assert_eq!(
            crate::workspace::vortex_game_for_root(&root),
            Some(vortex.to_string()),
            "{} compiled Vortex bucket",
            adapter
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
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = load_packages(&roots).expect("load bundled packages");
    let spec_for = |adapter: &str| {
        return set
            .records()
            .iter()
            .find_map(|record| match &record.outcome
            {
                PackageOutcome::Loaded(package)
                    if package.is_game_package() && package.game == game_id(adapter) =>
                {
                    package.bootstrap.clone()
                }
                _ => None,
            })
            .expect("bundled adapter package declares bootstrap data");
    };
    let sr2 = spec_for(ADAPTER_ROW_2);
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
    let sr3 = spec_for(ADAPTER_ROW_3);
    assert!(sr3
        .checks
        .iter()
        .any(|check| check.id == "packfiles" && check.path == "packfiles/pc" && check.required));
    assert_eq!(sr3.large_address_aware.len(), 2);
    assert!(sr3
        .large_address_aware
        .iter()
        .any(|check| check.path == "SaintsRowTheThird_DX11.exe"));
    let remastered = spec_for(ADAPTER_ROW_3_REMASTERED);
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
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        let package = bundled_package(&set, adapter);
        let deployment = package.deployment.as_ref().expect("deployment data");
        assert_eq!(deployment.strategy, DeploymentStrategy::Copy, "{}", adapter);
        let selection = crate::game::StrategySelection::for_package(&package);
        assert_eq!(selection.deployment, deployment.strategy.id(), "{}", adapter);
    }
    for strategy in DeploymentStrategy::ALL
    {
        assert_eq!(DeploymentStrategy::from_id(strategy.id()), Some(strategy));
    }
    assert!(DeploymentStrategy::from_id("copy")
        .expect("copy deployment strategy")
        .supports_journaled_materialization());
}

#[test]
fn unknown_folder_placement_is_an_adapter_strategy()
{
    let set = bundled_packages();
    let root = PathBuf::from("game");
    let map_for = |adapter: &str| {
        let package = bundled_package(&set, adapter);
        let spec = package.placement.as_ref().expect("bundled placement data");
        return DestinationMap::from_spec(spec);
    };
    let _ = root;
    assert!(map_for(ADAPTER_V).keeps_unknown_folders());
    assert!(map_for(ADAPTER_IV).keeps_unknown_folders());
    assert!(!map_for(ADAPTER_SA).keeps_unknown_folders());
    assert!(!map_for(ADAPTER_ROW_2).keeps_unknown_folders());
}

#[test]
fn saves_selection_is_authoritative()
{
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        let package = bundled_package(&set, adapter);
        let saves = package.saves.as_ref().expect("bundled package declares saves data");
        assert_eq!(
            saves.strategy,
            Some(SaveStrategy::RuleScan),
            "{} saves policy names a typed host strategy",
            adapter
        );
        let selection = crate::game::StrategySelection::for_package(&package);
        assert_eq!(selection.saves, SaveStrategy::RuleScan.id(), "{}", adapter);
    }
}

#[test]
fn strategy_selection_reports_the_policies_execution_reads()
{
    let set = bundled_packages();
    for adapter in SAMPLE_ADAPTERS
    {
        let package = bundled_package(&set, adapter);
        let selection = crate::game::StrategySelection::for_package(&package);
        let placement = package.placement.as_ref().expect("bundled placement data");
        assert_eq!(
            selection.placement,
            placement
                .strategy
                .as_ref()
                .expect("bundled placement strategy")
                .id(),
            "{} placement",
            adapter
        );
        assert_eq!(
            placement.strategy,
            PlacementStrategy::from_id(&selection.placement),
            "{} placement strategy resolves back",
            adapter
        );
        let deployment = package.deployment.as_ref().expect("bundled deployment data");
        assert_eq!(
            selection.deployment,
            deployment.strategy.id(),
            "{} deployment",
            adapter
        );
        assert_eq!(
            DeploymentStrategy::from_id(&selection.deployment),
            Some(deployment.strategy.clone()),
            "{} deployment strategy resolves back",
            adapter
        );
        let conflicts = package.conflicts.as_ref().expect("bundled conflicts data");
        assert_eq!(
            selection.conflict,
            conflicts.strategy.id(),
            "{} conflict",
            adapter
        );
        assert_eq!(
            ConflictStrategy::from_id(&selection.conflict),
            Some(conflicts.strategy.clone()),
            "{} conflict strategy resolves back",
            adapter
        );
        let load_order = package.load_order.as_ref().expect("bundled load-order data");
        assert_eq!(
            selection.load_order,
            load_order.strategy.id(),
            "{} load order",
            adapter
        );
        assert_eq!(
            LoadOrderStrategy::from_id(&selection.load_order),
            Some(load_order.strategy.clone()),
            "{} load order strategy resolves back",
            adapter
        );
        let launch = package.launch.as_ref().expect("bundled launch data");
        assert_eq!(
            selection.launch,
            launch.strategy.as_ref().expect("launch strategy").id(),
            "{} launch",
            adapter
        );
        assert_eq!(
            LaunchStrategy::from_id(&selection.launch),
            launch.strategy.clone(),
            "{} launch strategy resolves back",
            adapter
        );
        let saves = package.saves.as_ref().expect("bundled saves data");
        assert_eq!(
            selection.saves,
            saves.strategy.as_ref().expect("saves strategy").id(),
            "{} saves",
            adapter
        );
        assert_eq!(
            saves.strategy,
            SaveStrategy::from_id(&selection.saves),
            "{} saves strategy resolves back",
            adapter
        );
        let bootstrap = package.bootstrap.as_ref().expect("bundled bootstrap data");
        assert_eq!(
            selection.bootstrap,
            bootstrap.strategy.as_ref().expect("bootstrap strategy").id(),
            "{} bootstrap",
            adapter
        );
        assert_eq!(
            bootstrap.strategy,
            BootstrapStrategy::from_id(&selection.bootstrap),
            "{} bootstrap strategy resolves back",
            adapter
        );
    }

    // Changing the policy file that executes a strategy changes both the
    // typed strategy execution uses and the reported selection; there is no
    // separate declared id that can drift from execution.
    let mut package = bundled_package(&set, ADAPTER_IV);
    package.conflicts.as_mut().expect("conflicts data").strategy = ConflictStrategy::ResourceIdentity;
    package.load_order.as_mut().expect("load-order data").strategy = LoadOrderStrategy::FolderPriority;
    let selection = crate::game::StrategySelection::for_package(&package);
    let conflict = package.conflicts.as_ref().expect("conflicts").strategy.clone();
    let load_order = package.load_order.as_ref().expect("load order").strategy.clone();
    assert_eq!(selection.conflict, conflict.id());
    assert_eq!(selection.conflict, "resource-identity");
    assert!(conflict.merges_game_resources());
    assert_eq!(selection.load_order, load_order.id());
    assert_eq!(selection.load_order, "profile");
    assert_eq!(load_order, LoadOrderStrategy::FolderPriority);
}

#[test]
fn save_locations_and_scans_are_adapter_strategies()
{
    let set = bundled_packages();
    let spec_for = |adapter: &str| return package_save_spec(&set, adapter);
    let iv = spec_for(ADAPTER_IV);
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
    let v = spec_for(ADAPTER_V);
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
    let sr2 = spec_for(ADAPTER_ROW_2);
    assert_eq!(
        sr2.local_app_data_folder.as_deref(),
        Some(["THQ".to_string(), "Saints Row 2".to_string()].as_slice())
    );
    assert!(sr2.suffixes.iter().any(|suffix| suffix == ".bbsave"));
    assert!(sr2.snapshot_extra_files.iter().any(|file| file == "profile.dat"));
    for adapter in [ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED]
    {
        let spec = spec_for(adapter);
        assert!(spec.suffixes.iter().any(|suffix| suffix == ".sr3s_pc"));
        assert!(spec.suffixes.iter().any(|suffix| suffix == ".sr3s"));
    }
    let sa = spec_for(ADAPTER_SA);
    assert!(sa
        .digit_prefix_suffixes
        .iter()
        .any(|(prefix, suffix)| prefix == "gtasasf" && suffix == ".b"));
    assert!(sa.snapshot_extra_files.iter().any(|file| file == "gta_sa.set"));
}
