//! Tests of the `ModLoader` priorities a run writes: the constraint solver, load-order rank, the priority limit and pins.

use crate::prelude::FixtureValue;
use super::super::{materialize_profile_for_run, loader_run_profile};
use crate::prelude::*;
use super::*;

pub(super) const SAMPLE_ORDER_LEN: usize = 3;

#[test]
fn priority_solver_puts_proper_fixes_after_rosa()
{
    let mods = vec![
        BTreeSet::from(["Proper Fixes".to_string()]),
        BTreeSet::from(["Unrelated".to_string()]),
        BTreeSet::from(["RoSA Project Evolved".to_string()]),
    ];
    let constraints = [super::super::PriorityConstraint {
        id: "test-priority".to_string(),
        above_contains: "proper fixes".to_string(),
        below_contains: "rosa".to_string(),
    }];
    let order = super::super::solve_folder_order_with(&mods, &constraints)
        .fixture("constraints are satisfiable");
    let position = |needle: &str| {
        order
            .iter()
            .map(String::as_str)
            .position(|folder| folder.eq_ignore_ascii_case(needle))
            .fixture("folder is present")
    };
    assert!(position("Proper Fixes") > position("RoSA Project Evolved"));
    assert_eq!(order.len(), SAMPLE_ORDER_LEN);
}

#[test]
fn priority_solver_without_constraints_preserves_load_order()
{
    let mods = vec![
        BTreeSet::from(["First".to_string()]),
        BTreeSet::from(["Second".to_string()]),
    ];
    assert_eq!(
        super::super::solve_folder_order_with(&mods, &[]).fixture("no constraints"),
        vec!["First".to_string(), "Second".to_string()]
    );
}

#[test]
fn materialize_writes_modloader_priorities_from_load_order()
{
    let game_root = test_root("materialize_ml_priorities");
    let early_source = game_root.join("sources").join("early");
    let late_source = game_root.join("sources").join("late");
    let early_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("early")
        .join("mod.json");
    let late_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("late")
        .join("mod.json");
    fs::create_dir_all(early_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(late_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::write(early_source.join("payload").join("left.dff"), "e").fixture("the test fixture is created before this assertion reads it");
    fs::write(late_source.join("payload").join("right.dff"), "l").fixture("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
    // Each mod is sandboxed in its own modloader/<folder>; on disk they never
    // collide, so only the written priority can order them.
    write_test_mod_config(
        &early_config,
        "early",
        &early_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/early_mod",
        },
    );
    write_test_mod_config(
        &late_config,
        "late",
        &late_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/late_mod",
        },
    );
    write_profile_entries(
        &game_root,
        &[
            test_profile_entry("late", TestModState::Enabled, SECOND_LOAD_ORDER, &late_config),
            test_profile_entry("early", TestModState::Enabled, FIRST_LOAD_ORDER, &early_config),
        ],
    );
    let foretold = crate::workspace::folder_priorities_by_order(&game_root, "default").fixture("the order of the mods can be worked out");

    let journal = materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
    // Later load order -> higher ModLoader priority (wins at runtime, where
    // the run's -modprof profile applies, not the untouched active one).
    let priorities = crate::planning::read_folder_loader_priorities_for_profile(&game_root, "default").fixture("the test fixture is created before this assertion reads it");
    assert!(
        priorities.for_folder("late_mod") > priorities.for_folder("early_mod"),
        "later mod must get higher ModLoader priority; ini was:\n{ini}"
    );
    for folder in ["late_mod", "early_mod"]
    {
        assert_eq!(foretold.for_folder(folder), priorities.for_folder(folder), "what is shown before a run is what the run writes");
    }
    // Written into a manager-owned native profile that inherits Default.
    assert!(
        ini.contains("[Profiles.SAMM_default.Priority]"),
        "ini was:\n{ini}"
    );
    assert!(
        ini.contains("[Profiles.SAMM_default.Config]"),
        "ini was:\n{ini}"
    );
    assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
    // That profile is what the run activates via -modprof.
    assert_eq!(
        loader_run_profile(&game_root, "default").as_deref(),
        Some("SAMM_default")
    );
    // The ini write is journaled, so an ephemeral run's rollback restores it.
    let journal_text = fs::read_to_string(&journal).fixture("the test fixture is created before this assertion reads it");
    assert!(
        journal_text.contains("modloader.ini"),
        "ini write should be journaled for rollback"
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

/// More ModLoader folders than ModLoader's default `PriorityLimit` of 100.
pub(super) const OVERFLOW_FOLDER_COUNT: usize = 120;

#[test]
fn more_modloader_folders_than_the_priority_limit_keep_their_order()
{
    // ModLoader clamps every priority to `[Folder.Config] PriorityLimit`
    // (100 unless set) and breaks ties by folder name. Spreading 120
    // folders over 100 values tied neighbours, so the folder name, not
    // the profile's load order, decided which of them won.
    let game_root = test_root("priority_limit_overflow");
    let folder_loader = game_root.join("modloader");
    fs::create_dir_all(&folder_loader).fixture("create fixture");
    let mut entries = Vec::new();
    for index in 0..OVERFLOW_FOLDER_COUNT
    {
        // Names run against load order, so a name tie-break reverses it.
        let id = format!("m{:03}", OVERFLOW_FOLDER_COUNT - index);
        let config = game_root.join(".sa-mod-manager").join("mods").join(&id).join("mod.json");
        let target = format!("modloader/{id}");
        write_test_mod_config(
            &config,
            &id,
            &game_root.join("sources").join(&id),
            TestModConfigRoot {
                source: "payload",
                target: &target,
            },
        );
        let load_order = i32::try_from(index).fixture("a small load order");
        let entry = test_profile_entry(&id, TestModState::Enabled, load_order, &config);
        entries.push(entry);
    }
    let rendered = super::super::render_profile_loader_config(
        "",
        "default",
        super::super::FolderLoaderRender {
            entries: &entries,
            folder_overrides: &BTreeMap::new(),
            ignore_files: &[],
            loader_root_folder: &folder_loader,
            loader_folders: &crate::planning::LoaderFolders::of_game(&game_root),
            rules: &crate::planning::LoaderRules::of_game(&game_root),
        },
    )
    .fixture("render profile")
    .fixture("the profile is rendered");
    let limit = crate::planning::LoaderRules::of_game(&game_root).priority_limit(&rendered);
    let priorities = crate::planning::LoaderRules::of_game(&game_root).parse_priorities_for(&rendered, "SAMM_default");
    let in_load_order: Vec<i32> = entries
        .iter()
        .map(|entry| priorities.by_folder.get(&entry.id).copied().unwrap_or_default())
        .collect();
    assert!(
        in_load_order.windows(PAIR_WINDOW).all(|pair| matches!(pair, [lower, higher] if lower < higher)),
        "every later folder outranks the one before it: {in_load_order:?}"
    );
    assert!(
        in_load_order.iter().all(|priority| *priority <= limit),
        "ModLoader keeps each priority only up to the ini's limit {limit}: {in_load_order:?}"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_folder_priority_pinned_above_the_limit_outranks_the_others()
{
    // `profile-priority p cara 150` pins a folder above ModLoader's
    // default PriorityLimit (100) so it wins. The pin was clamped to the
    // limit, where the last folder of the load order already sat: the two
    // tied, and ModLoader's folder-name tie-break, not the pin, decided.
    let game_root = test_root("pinned_above_limit");
    let folder_loader = game_root.join("modloader");
    fs::create_dir_all(&folder_loader).fixture("create fixture");
    let mut entries = Vec::new();
    for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
    {
        let config = game_root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        let target = format!("modloader/{id}");
        write_test_mod_config(
            &config,
            id,
            &game_root.join("sources").join(id),
            TestModConfigRoot {
                source: "payload",
                target: &target,
            },
        );
        let load_order = i32::try_from(load_order).fixture("a small load order");
        let entry = test_profile_entry(id, TestModState::Enabled, load_order, &config);
        entries.push(entry);
    }
    // literal: allow: the fixture value is the specimen under judgment
    let pinned: BTreeMap<String, i32> = [("cara".to_string(), 150)].into_iter().collect();
    let rendered = super::super::render_profile_loader_config(
        "",
        "default",
        super::super::FolderLoaderRender {
            entries: &entries,
            folder_overrides: &pinned,
            ignore_files: &[],
            loader_root_folder: &folder_loader,
            loader_folders: &crate::planning::LoaderFolders::of_game(&game_root),
            rules: &crate::planning::LoaderRules::of_game(&game_root),
        },
    )
    .fixture("render profile")
    .fixture("the profile is rendered");
    let limit = crate::planning::LoaderRules::of_game(&game_root).priority_limit(&rendered);
    let priorities = crate::planning::LoaderRules::of_game(&game_root).parse_priorities_for(&rendered, "SAMM_default");
    let pinned_folder = priorities.by_folder.get("cara").copied().unwrap_or_default();
    let later_folder = priorities.by_folder.get("carb").copied().unwrap_or_default();
    assert!(
        pinned_folder > later_folder,
        "the pinned folder outranks the later one: cara {pinned_folder}, carb {later_folder}\n{rendered}"
    );
    assert!(pinned_folder <= limit, "ModLoader keeps the pin under the ini's limit {limit}:\n{rendered}");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
