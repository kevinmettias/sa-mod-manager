use super::*;
use super::candidate_operations::wrapper_stripped_source;
use super::option_overlays::is_option_overlay;
use super::plan_assembly::dedupe_operations;
use super::source_stats::SourceStats;

mod declared_game_folders;
mod declared_script_runtime;
mod source_stats_fixture;

use self::source_stats_fixture::{
    EXPECTED_ARCHIVE_BYTES, EXPECTED_ARCHIVE_ENTRY_COUNT, EXPECTED_ROOT_BYTES, EXPECTED_ROOT_ENTRY_COUNT,
    TEST_ANIM_BYTES, TEST_ARCHIVE_BYTES, TEST_HANDLING_BYTES, TEST_LOOKALIKE_BYTES, TEST_MODEL_BYTES,
};

/// Fixture values: the decomposed operations under judgment are what these name.
const SAMPLE_COUNT: usize = 2;
const SAMPLE_SIZE: u64 = 2;

fn kind(key: &str) -> TargetKind
{
    return TargetKind::custom(
        crate::prelude::DestinationId::parse(key).expect("destination id"),
    );
}

#[test]
fn modloader_kind_follows_the_resolved_runtime()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let sa_root = env::temp_dir().join(format!(
        "sa-mod-manager-build-kind-sa-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&sa_root).expect("create SA kind fixture");
    fs::write(sa_root.join("gta_sa.exe"), b"exe").expect("write SA executable");
    let sa_placement = PlanPlacement::resolve(&sa_root);
    assert_eq!(
        sa_placement.resolve_target_kind(kind("modloader")),
        kind("modloader")
    );
    assert_eq!(
        sa_placement.resolve_target_kind(kind("asi")),
        kind("asi")
    );
    fs::remove_dir_all(&sa_root).expect("remove SA kind fixture");
    let iv_root = env::temp_dir().join(format!(
        "sa-mod-manager-build-kind-iv-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&iv_root).expect("create GTA IV kind fixture");
    fs::write(iv_root.join("GTAIV.exe"), b"exe").expect("write GTA IV executable");
    let iv_placement = PlanPlacement::resolve(&iv_root);
    assert_eq!(
        iv_placement.resolve_target_kind(kind("modloader")),
        TargetKind::DIRECT_MANAGED
    );
    assert_eq!(
        iv_placement.resolve_target_kind(kind("asi")),
        kind("asi")
    );
    fs::remove_dir_all(&iv_root).expect("remove GTA IV kind fixture");
}

/// CLEO components and the folder under `/game` each one routes to.
const SAMPLE_CLEO_TARGETS: [(Component, &str); 5] = [
    (Component::CLEO, "CLEO"),
    (Component::CLEO_TEXT, "CLEO/cleo_text"),
    (Component::CLEO_PLUGIN, "CLEO/cleo_plugins"),
    (Component::CLEO_MODULES, "CLEO/cleo_modules"),
    (Component::CLEO_SAVES, "CLEO/cleo_saves"),
];

#[test]
fn cleo_components_route_to_their_own_folders()
{
    let game = env::temp_dir().join(format!(
        "sa-mod-manager-cleo-targets-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&game).expect("the test fixture is created before this assertion reads it");
    fs::write(game.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let placement = PlanPlacement::resolve(&game);
    for (component, relative) in SAMPLE_CLEO_TARGETS
    {
        let kind = target_kind(&candidate_with(component), &placement);
        assert_eq!(target_root_for(&placement, &kind, "pkg"), game.join(relative));
    }
    fs::remove_dir_all(&game).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn an_option_variant_is_retargeted_onto_the_modloader_tree_it_variants()
{
    let small: BTreeSet<String> = ["MixSets.ini".to_string()].into();
    let large: BTreeSet<String> =
        ["MixSets.asi".to_string(), "MixSets.ini".to_string()].into();
    let loader_kind = TargetKind::custom(
        crate::prelude::DestinationId::parse("modloader").expect("destination id"),
    );
    let tree = operation_error(loader_kind.clone(), "/game/modloader/100_pkg", SAMPLE_COUNT);
    assert!(
        is_option_overlay(&small, &tree, &large, &loader_kind),
        "a one-file settings variant overlays the tree that ships the same file name"
    );
    assert!(
        !is_option_overlay(&large, &tree, &large, &loader_kind),
        "equal file sets are alternatives, not an overlay of one another"
    );
    let direct = operation_error(TargetKind::DIRECT_MANAGED, "/game", SAMPLE_COUNT);
    assert!(
        !is_option_overlay(&small, &direct, &large, &loader_kind),
        "only a ModLoader tree owns the overlay destination"
    );
}

#[test]
fn a_package_component_keeps_its_open_target_kind()
{
    let mut candidate = candidate_with(Component::ASI);
    candidate.component_paths.clear();
    candidate.package_component =
        Some(crate::prelude::ComponentId::parse("seventh-route").expect("component id"));
    let placement = PlanPlacement::resolve(Path::new("/sa-mod-manager-no-game"));
    assert_eq!(
        target_kind(&candidate, &placement),
        TargetKind::custom(
            crate::prelude::DestinationId::parse("seventh-route").expect("destination id")
        )
    );
}

fn operation_error(kind: TargetKind, target: &str, files: usize) -> InstallOperation
{
    return InstallOperation {
        source_root: "Pack".to_string(),
        target_kind: kind,
        target_root: PathBuf::from(target),
        file_count: files,
        total_bytes: files as u64,
        notes: Vec::new(),
        optional: true,
    };
}

#[test]
fn wrapper_shape_strips_the_single_top_folder()
{
    let entries = vec![
        PackageEntry {
            path: "SomeMod/CLEO/a.cs".to_string(),
            size: 1,
            is_dir: false,
        },
        PackageEntry {
            path: "SomeMod/CLEO/b.cs".to_string(),
            size: SAMPLE_SIZE,
            is_dir: false,
        },
    ];
    assert_eq!(
        wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &entries),
        "SomeMod"
    );
    // A non-wrapper shape or an explicit inner source is left unchanged.
    assert_eq!(
        wrapper_stripped_source(".".to_string(), Some(PackageShape::Mixed), &entries),
        "."
    );
    assert_eq!(
        wrapper_stripped_source("SomeMod".to_string(), Some(PackageShape::WrapperFolder), &entries),
        "SomeMod"
    );
    // A package-root file means there is no single wrapper to strip.
    let mut with_root_file = entries;
    with_root_file.push(PackageEntry {
        path: "loose.txt".to_string(),
        size: 1,
        is_dir: false,
    });
    assert_eq!(
        wrapper_stripped_source(".".to_string(), Some(PackageShape::WrapperFolder), &with_root_file),
        "."
    );
}

#[test]
fn gta_iv_targets_route_plugins_scripts_and_overlays()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-iv-targets-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    let game = root.clone();
    let placement = PlanPlacement::resolve(&game);

    assert_eq!(target_root_for(&placement, &kind("asi"), "pkg"), game.join("plugins"));
    assert_eq!(target_root_for(&placement, &kind("cleo"), "pkg"), game.join("scripts"));
    assert_eq!(target_root_for(&placement, &kind("scripts"), "pkg"), game.join("scripts"));
    assert_eq!(target_root_for(&placement, &TargetKind::BOOTSTRAP, "pkg"), game);
    assert_eq!(
        placement.overlay_target("update/pc"),
        Some(game.join("update").join("pc"))
    );
    assert_eq!(placement.overlay_target("update"), Some(game.join("update")));
    assert_eq!(placement.overlay_target("plugins"), Some(game.join("plugins")));
    assert_eq!(placement.overlay_target("docs"), None);
    // Wrapper prefixes do not hide the game tree.
    assert_eq!(
        placement.overlay_target("Some Mod/Main Files/common"),
        Some(game.join("common"))
    );
    // Install-container aliases are stripped, not nested.
    assert_eq!(placement.overlay_target("GTAIV/pc"), Some(game.join("pc")));
    assert_eq!(
        placement.overlay_target("EFLC/TBoGT/common"),
        Some(game.join("TBoGT").join("common"))
    );
    assert_eq!(
        placement.overlay_target("Responsive Plus/IV/common"),
        Some(game.join("common"))
    );

    // ScriptHookDotNet scripts are classified as script-folder content.
    let mut components = BTreeSet::new();
    classify_component("MyScript.net.dll", &mut components);
    assert!(components.contains(&Component::SCRIPTS));

    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn source_stats_index_matches_exact_and_prefix_but_not_lookalikes()
{
    let index = index_of(&[
        ("data", TEST_ARCHIVE_BYTES),
        ("data.bak", TEST_LOOKALIKE_BYTES), // lookalike: sorts between "data" and "data/" but must not match
        ("data/handling.cfg", TEST_HANDLING_BYTES),
        ("data/anim/x", TEST_ANIM_BYTES),
        ("models/left.dff", TEST_MODEL_BYTES),
    ]);

    // exact ("data") + everything under "data/", excluding "data.bak"
    assert_eq!(
        index.stats("data"),
        SourceStats { file_count: EXPECTED_ARCHIVE_ENTRY_COUNT, total_bytes: EXPECTED_ARCHIVE_BYTES }
    );
    assert_eq!(index.stats("data/anim"), SourceStats { file_count: 1, total_bytes: TEST_ANIM_BYTES });
    assert_eq!(index.stats("models"), SourceStats { file_count: 1, total_bytes: TEST_MODEL_BYTES });
    assert_eq!(index.stats("missing"), SourceStats { file_count: 0, total_bytes: 0 });
    assert_eq!(
        index.stats("."),
        SourceStats { file_count: EXPECTED_ROOT_ENTRY_COUNT, total_bytes: EXPECTED_ROOT_BYTES }
    );
}

fn index_of(paths: &[(&str, u64)]) -> SourceStatsIndex
{
    let mut entries: Vec<(String, u64)> = paths
        .iter()
        .map(|(path, size)| (normalize_path(path), *size))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let total = SourceStats { file_count: entries.len(), total_bytes: entries.iter().map(|(_, size)| size).sum() };
    return SourceStatsIndex { entries, total };
}

#[test]
fn source_overlap_is_segment_aware_and_root_covers_everything()
{
    assert!(has_source_overlap("modloader", "modloader/.data"));
    assert!(has_source_overlap("modloader/.data", "modloader"));
    assert!(has_source_overlap(".", "CLEO"));
    assert!(has_source_overlap("CLEO", "CLEO"));
    assert!(!has_source_overlap("CLEO", "CLEOPlus"));
    assert!(!has_source_overlap("modloader", "modloader2"));
}

#[test]
fn dedupe_operations_collapses_identical_roots_but_keeps_distinct_targets()
{
    let game = Path::new("/game");
    let mut operations = vec![
        test_operation("modloader", game.join("modloader"), kind("modloader")),
        test_operation("modloader", game.join("modloader"), kind("modloader")),
        test_operation("CLEO", game.join("CLEO"), kind("cleo")),
    ];
    dedupe_operations(&mut operations);
    let [first, second] = operations.as_slice() else {
        panic!("expected two operations after deduplication, got {}", operations.len());
    };
    assert_eq!(first.source_root, "modloader");
    assert_eq!(second.target_kind, kind("cleo"));
}

fn test_operation(source: &str, target: PathBuf, kind: TargetKind) -> InstallOperation
{
    return InstallOperation {
        source_root: source.to_string(),
        target_kind: kind,
        target_root: target,
        file_count: 1,
        total_bytes: 1,
        notes: Vec::new(),
        optional: false,
    };
}

#[test]
fn option_detection_matches_path_segments_not_file_names()
{
    assert!(!is_optional_source("ExtendedCameraSettings.asi", &[]));
    assert!(!is_optional_source("Extras/trainer.exe", &[]));
    assert!(is_optional_source("Optional/extra.dll", &[]));
    assert!(is_optional_source("Bonus/content", &[]));
    assert!(is_optional_source("720p", &["720p".to_string()]));
}

#[test]
fn payloads_with_runtime_files_are_bootstrap_roots()
{
    let placement = PlanPlacement::resolve(Path::new("/sa-mod-manager-no-game"));
    let mut loader = candidate_with(Component::ASI);
    loader.file_paths = vec!["bin/dinput8.dll".to_string()];
    assert_eq!(target_kind(&loader, &placement), TargetKind::BOOTSTRAP);

    let mut executable = candidate_with(Component::ASI);
    executable.file_paths = vec!["GTA5.exe".to_string()];
    assert_eq!(target_kind(&executable, &placement), TargetKind::BOOTSTRAP);

    // Without a game nothing says where a plugin goes, so it stays the kind of content it is.
    let ordinary = candidate_with(Component::ASI);
    assert_eq!(
        target_kind(&ordinary, &placement),
        TargetKind::custom(crate::prelude::DestinationId::parse("plugin").expect("destination id"))
    );
}

#[test]
fn unnamed_gta_payload_folders_keep_their_name_under_the_game_root()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gtav-folder-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let placement = PlanPlacement::resolve(&root);
    let mut folder = candidate_with(Component::MODLOADER_CONTENT);
    folder.source_root = "menyooStuff".to_string();
    folder.file_paths = vec!["menyooStuff/config.xml".to_string()];
    assert_eq!(
        adapter_unknown_folder_target(&placement, "menyooStuff", &folder),
        Some(root.join("menyooStuff"))
    );

    let mut file = candidate_with(Component::ASI);
    file.source_root = "plugin.asi".to_string();
    file.file_paths = vec!["plugin.asi".to_string()];
    assert_eq!(
        adapter_unknown_folder_target(&placement, "plugin.asi", &file),
        None
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn same_target_root_ignores_case_and_separator_spelling()
{
    let game = Path::new("/game");
    assert!(is_same_target_root(
        &game.join("modloader").join("SomeMod"),
        &game.join("modloader\\someMod")
    ));
    assert!(!is_same_target_root(&game.join("modloader"), &game.join("CLEO")));
}

fn candidate_with(component: Component) -> InstallCandidate
{
    let target = crate::settings::component_rules()
        .iter()
        .filter(|rule| return rule.component == component)
        .find_map(|rule| return rule.strategy.clone())
        .unwrap_or(TargetStrategy::OTHER);
    return InstallCandidate {
        source_root: "pkg".to_string(),
        target_strategy: target.label().to_string(),
        target,
        package_component: None,
        file_count: 1,
        total_bytes: 1,
        component_paths: BTreeSet::from([component]),
        notes: BTreeSet::new(),
        file_paths: vec!["pkg/file".to_string()],
    };
}
