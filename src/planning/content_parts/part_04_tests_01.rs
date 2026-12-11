/// Fixture values: the content index under judgment is what these name.
const SAMPLE_PROVIDER_COUNT: usize = 3;
const SAMPLE_PRIORITY: i32 = 10;
const SAMPLE_OVERRIDE_PRIORITY: i32 = 80;
const SAMPLE_PARENT_PRIORITY: i32 = 90;
    use super::{EXPECTED_GROUP_ENTRY_COUNT, EXPECTED_HANDLING_FILE_COUNT, EXPECTED_LOG_ERROR_COUNT, MODLOADER_BUILTIN_DEFAULT_PRIORITY, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_DEFAULT_PRIORITY, MODLOADER_TEST_HIGH_PRIORITY, MODLOADER_TEST_LIMIT, MODLOADER_TEST_LOW_PRIORITY, MODLOADER_TEST_MID_PRIORITY, MODLOADER_TEST_EXTENDED_LIMIT, ModLoaderManagedProfileRender, asi_view, build_content_index, cleo_view, group_entries, is_mergeable_game_resource_file, modloader_conflicts, modloader_folder_from_target, modloader_virtual_asset, modloader_active_profile, modloader_managed_profile_name, modloader_priority_limit, parse_modloader_log, parse_modloader_priorities, parse_modloader_priorities_for, per_mod_flags, render_modloader_managed_profile, render_modloader_priority_ini, set_folder_config_profile, spread_priority};
    use crate::prelude::*;

    struct TestInstallRoot<'a>
    {
        source: &'a str,
        target: &'a str,
        kind: &'a str,
    }

    fn install_root_fixture(root: TestInstallRoot<'_>) -> ModInstallRootJson
    {
        let source = root.source;
        let target = root.target;
        let kind = root.kind;
        return ModInstallRootJson {
            source: source.to_string(),
            target: target.to_string(),
            kind: kind.to_string(),
            enabled: true,
            optional: false,
        };
    }

    #[test]
    fn single_file_roots_index_their_file_names()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-single-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("EarShot.dll"), "a");
        write_file(&b.join("d3d9.dll"), "b");
        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: "EarShot.dll",
                    target: ".",
                    kind: "direct",
                })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: "d3d9.dll",
                    target: ".",
                    kind: "direct",
                })],
            },
        ];

        let index = build_content_index(&mods);
        // Two different single-file roots at the game root are distinct targets,
        // never one empty path shared by both.
        assert!(!index.entries.iter().any(|entry| entry.target.is_empty()));
        assert!(index.entries.iter().any(|entry| entry.target == "EarShot.dll"));
        assert!(index.entries.iter().any(|entry| entry.target == "d3d9.dll"));
        assert!(!index
            .entries
            .iter()
            .any(|entry| entry.providers.len() > 1));
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn spellings_of_one_target_folder_index_as_one_target()
    {
        // The run resolves `./data`, `data/` and `data//` to the game's data
        // folder, but the index kept them as written: three mods writing
        // data/handling.cfg showed three targets and no conflict.
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-spelling-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mods: Vec<IndexedMod> = [("plain", "data"), ("dotted", "./data"), ("doubled", "data//")]
            .into_iter()
            .map(|(id, target)| {
                let source_root = base.join(id);
                write_file(&source_root.join("payload").join("handling.cfg"), id);
                return IndexedMod {
                    id: id.to_string(),
                    skip_files: Vec::new(),
                    source_root,
                    roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target, kind: "direct" })],
                };
            })
            .collect();

        let index = build_content_index(&mods);

        assert_eq!(index.entries.len(), 1, "{:?}", index.entries);
        assert_eq!(index.entries[0].target, "data/handling.cfg");
        assert_eq!(index.entries[0].providers.len(), SAMPLE_PROVIDER_COUNT);
        fs::remove_dir_all(&base).expect("remove fixture");
    }

    #[test]
    fn later_mod_wins_a_conflicting_target_and_is_flagged()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let early = base.join("early");
        let late = base.join("late");
        write_file(&early.join("payload").join("handling.cfg"), "early");
        write_file(&late.join("payload").join("handling.cfg"), "late");

        let mods = vec![
            IndexedMod {
                id: "early".to_string(),
                skip_files: Vec::new(),
                source_root: early.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
            },
            IndexedMod {
                id: "late".to_string(),
                skip_files: Vec::new(),
                source_root: late.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
            },
        ];

        let index = build_content_index(&mods);
        assert_eq!(index.entries.len(), 1);
        let entry = &index.entries[0];
        assert_eq!(entry.target, "data/handling.cfg");
        assert_eq!(entry.category, ContentCategory::Data);
        assert_eq!(entry.providers, vec!["early", "late"]);
        assert_eq!(entry.winner(), "late");
        assert!(entry.is_conflict());
        assert_eq!(index.conflict_count(), 1);
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn per_mod_flags_mark_winner_and_loser_of_a_conflict()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-flags-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let early = base.join("early");
        let late = base.join("late");
        write_file(&early.join("p").join("handling.cfg"), "e");
        write_file(&early.join("p").join("solo.dat"), "e");
        write_file(&late.join("p").join("handling.cfg"), "l");

        let mods = vec![
            IndexedMod {
                id: "early".to_string(),
                skip_files: Vec::new(),
                source_root: early.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
            },
            IndexedMod {
                id: "late".to_string(),
                skip_files: Vec::new(),
                source_root: late.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
            },
        ];
        let index = build_content_index(&mods);
        let flags = per_mod_flags(&index);

        let early_flags = flags.get("early").expect("the test fixture is created before this assertion reads it");
        assert!(early_flags.overwritten, "early loses handling.cfg");
        assert!(!early_flags.overwrites_others);
        assert_eq!(early_flags.file_count, EXPECTED_HANDLING_FILE_COUNT);

        let late_flags = flags.get("late").expect("the test fixture is created before this assertion reads it");
        assert!(late_flags.overwrites_others, "late wins handling.cfg");
        assert!(!late_flags.overwritten);
        assert!(late_flags.categories.contains(&ContentCategory::Data));
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn case_variant_targets_are_one_conflict()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("Data").join("Thing.cfg"), "a");
        write_file(&b.join("data").join("thing.cfg"), "b");
        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "Data", target: ".", kind: "direct" })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
            },
        ];
        let index = build_content_index(&mods);
        assert_eq!(
            index.conflict_count(),
            1,
            "Windows paths differing only by case name the same file"
        );
        assert_eq!(
            index.entries[0].providers,
            vec!["a".to_string(), "b".to_string()]
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn cleo_saves_are_excluded_from_the_content_index()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        // Two mods both ship the same CLEO save file — normally a conflict.
        write_file(&a.join("s").join("slot1.sav"), "a");
        write_file(&b.join("s").join("slot1.sav"), "b");

        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
            },
        ];

        let index = build_content_index(&mods);
        assert!(
            index.entries.is_empty(),
            "CLEO save data is user data and must not be indexed"
        );
        assert_eq!(index.conflict_count(), 0, "save data is never a conflict");
        assert!(
            per_mod_flags(&index).is_empty(),
            "no mod is flagged for saves"
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn cleo_view_pairs_scripts_with_their_companions()
    {
        let script = content_entry_fixture("cleo/speedo.cs");
        let ini = content_entry_fixture("cleo/speedo.ini");
        let fxt = content_entry_fixture("cleo/speedo.fxt");
        let orphan = content_entry_fixture("cleo/shared_data.dat");
        let refs = vec![&script, &ini, &fxt, &orphan];

        let view = cleo_view(&refs);
        assert!(view.plugins.is_empty());
        assert_eq!(view.scripts.len(), 1);
        assert_eq!(view.scripts[0].script.target, "cleo/speedo.cs");
        let companions: Vec<&str> = view.scripts[0]
            .companions
            .iter()
            .map(|companion| companion.target.as_str())
            .collect();
        assert_eq!(companions, vec!["cleo/speedo.fxt", "cleo/speedo.ini"]);
        assert_eq!(view.loose.len(), 1);
        assert_eq!(view.loose[0].target, "cleo/shared_data.dat");
    }

    #[test]
    fn cleo_view_separates_plugins_from_scripts()
    {
        let script = content_entry_fixture("cleo/mod.cs");
        let compat = content_entry_fixture("cleo/legacy.cs4");
        let plugin = content_entry_fixture("cleo/cleo_plugins/SA.IniFiles.cleo");
        let refs = vec![&script, &compat, &plugin];

        let view = cleo_view(&refs);
        assert_eq!(view.plugins.len(), 1);
        assert_eq!(view.plugins[0].target, "cleo/cleo_plugins/SA.IniFiles.cleo");
        let scripts: Vec<&str> = view
            .scripts
            .iter()
            .map(|script| script.script.target.as_str())
            .collect();
        assert_eq!(scripts, vec!["cleo/legacy.cs4", "cleo/mod.cs"]);
    }

    #[test]
    fn asi_view_separates_plugins_from_loader_libraries()
    {
        let plugin = content_entry_fixture("scripts/CLEO.asi");
        let loader = content_entry_fixture("dinput8.dll");
        let config = content_entry_fixture("scripts/CLEO.ini");
        let refs = vec![&plugin, &loader, &config];

        let view = asi_view(&refs);
        assert_eq!(view.plugins.len(), 1);
        assert_eq!(view.plugins[0].target, "scripts/CLEO.asi");
        assert_eq!(view.loaders.len(), 1);
        assert_eq!(view.loaders[0].target, "dinput8.dll");
        assert_eq!(view.other.len(), 1);
        assert_eq!(view.other[0].target, "scripts/CLEO.ini");
    }

    #[test]
    fn modloader_priorities_parse_section_and_default()
    {
        let ini = "\
[Config]
DefaultPriority = 60

[Config.Priority]
; comment line
ImVehFt = 100
HD_Roads=30   ; inline comment
";
        let priorities = parse_modloader_priorities(ini);
        assert_eq!(priorities.default, MODLOADER_TEST_DEFAULT_PRIORITY);
        assert_eq!(priorities.for_folder("ImVehFt"), MODLOADER_TEST_LIMIT);
        // Case-insensitive folder lookup.
        assert_eq!(
            priorities.for_folder("hd_roads"),
            MODLOADER_TEST_LOW_PRIORITY
        );
        // Unknown folder falls back to the default.
        assert_eq!(
            priorities.for_folder("SomethingElse"),
            MODLOADER_TEST_DEFAULT_PRIORITY
        );
    }

    #[test]
    fn modloader_priorities_follow_one_profile_and_its_parents()
    {
        // Every manager profile leaves its own `SAMM_<profile>` section. All
        // priority sections were merged, so the last one in the file decided
        // every folder for every profile, and for the game's active profile.
        let ini = "\
[Folder.Config]
Profile = Default

[Profiles.Default.Priority]
Alpha = 10

[Profiles.SAMM_a.Config]
Parents = Default

[Profiles.SAMM_a.Priority]
Beta = 80

[Profiles.SAMM_b.Config]
Parents = Default

[Profiles.SAMM_b.Priority]
Alpha = 90
Beta = 5
";
        let active = parse_modloader_priorities(ini);
        assert_eq!(active.for_folder("alpha"), SAMPLE_PRIORITY);
        assert_eq!(active.for_folder("beta"), MODLOADER_BUILTIN_DEFAULT_PRIORITY);

        let managed = parse_modloader_priorities_for(ini, "SAMM_a");
        assert_eq!(managed.for_folder("alpha"), SAMPLE_PRIORITY, "inherited from Default");
        assert_eq!(managed.for_folder("beta"), SAMPLE_OVERRIDE_PRIORITY);
        let other = parse_modloader_priorities_for(ini, "SAMM_b");
        assert_eq!(other.for_folder("alpha"), SAMPLE_PARENT_PRIORITY, "the profile overrides its parent");
    }

    #[test]
    fn modloader_entries_group_by_their_sandboxed_folder()
    {
        let make = |target: &str| ContentEntry {
            target: target.to_string(),
            category: ContentCategory::ModLoader,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
        let a = make("modloader/ImVehFt/veh.dff");
        let b = make("modloader/ImVehFt/veh.txd");
        let c = make("modloader/HD_Roads/road.txd");
        let refs = vec![&a, &b, &c];

        let groups = group_entries(ContentCategory::ModLoader, &refs);
        let labels: Vec<&str> = groups.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, vec!["HD_Roads", "ImVehFt"]);
        let imvehft = groups.iter().find(|(label, _)| label == "ImVehFt").expect("the test fixture is created before this assertion reads it");
        assert_eq!(imvehft.1.len(), EXPECTED_GROUP_ENTRY_COUNT);
    }

    #[test]
    fn non_modloader_entries_group_by_winning_mod()
    {
        let entry = ContentEntry {
            target: "data/handling.cfg".to_string(),
            category: ContentCategory::Data,
            providers: vec!["early".to_string(), "late".to_string()],
            claims: Vec::new(),
        };
        let refs = vec![&entry];
        let groups = group_entries(ContentCategory::Data, &refs);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "late");
    }

    #[test]
    fn kinds_and_paths_route_to_the_right_viewers()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-cat-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let m = base.join("mod");
        write_file(&m.join("cleo").join("script.cs"), "x");
        write_file(&m.join("asi").join("plugin.asi"), "x");
        write_file(&m.join("ml").join("car.dff"), "x");
        write_file(&m.join("direct").join("text").join("american.gxt"), "x");

        let mods = vec![IndexedMod {
            id: "mod".to_string(),
            skip_files: Vec::new(),
            source_root: m.clone(),
            roots: vec![
                install_root_fixture(TestInstallRoot { source: "cleo", target: "cleo", kind: "cleo" }),
                install_root_fixture(TestInstallRoot { source: "asi", target: ".", kind: "asi" }),
                install_root_fixture(TestInstallRoot { source: "ml", target: "modloader/mymod", kind: "modloader" }),
                install_root_fixture(TestInstallRoot { source: "direct", target: ".", kind: "direct" }),
            ],
        }];

        let index = build_content_index(&mods);
        let category_of = |target: &str| {
            index
                .entries
                .iter()
                .find(|entry| entry.target == target)
                .map(|entry| entry.category)
        };
        assert_eq!(category_of("cleo/script.cs"), Some(ContentCategory::Cleo));
        assert_eq!(category_of("plugin.asi"), Some(ContentCategory::Asi));
        assert_eq!(
            category_of("modloader/mymod/car.dff"),
            Some(ContentCategory::ModLoader)
        );
        assert_eq!(
            category_of("text/american.gxt"),
            Some(ContentCategory::Text)
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn virtual_asset_strips_sandbox_and_img_container()
    {
        // Streamed model resolves by base name, ignoring the img container.
        assert_eq!(
            modloader_virtual_asset("modloader/ModA/gta3.img/infernus.dff").as_deref(),
            Some("infernus.dff")
        );
        assert_eq!(
            modloader_virtual_asset("modloader/ModB/infernus.dff").as_deref(),
            Some("infernus.dff")
        );
        // Non-streamed data keeps its relative path (minus the sandbox folder).
        assert_eq!(
            modloader_virtual_asset("modloader/ModA/data/handling.cfg").as_deref(),
            Some("data/handling.cfg")
        );
        // A bare sandbox folder with no file is not comparable.
        assert_eq!(modloader_virtual_asset("modloader/ModA").as_deref(), None);
    }

    #[test]
    fn modloader_conflicts_detected_across_sandbox_folders_with_priority_winner()
    {
        // Two vehicle mods each replace infernus.dff in their own folder — no
        // literal target collision, but a real ModLoader runtime conflict.
        let a = modloader_entry("modloader/ModA/infernus.dff");
        let b = modloader_entry("modloader/ModB/gta3.img/infernus.dff");
        let refs = vec![&a, &b];

        let mut priorities = ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };
        priorities
            .by_folder
            .insert("moda".to_string(), MODLOADER_TEST_LOW_PRIORITY);
        priorities
            .by_folder
            .insert("modb".to_string(), MODLOADER_TEST_HIGH_PRIORITY);

        let conflicts = modloader_conflicts(&refs, &priorities);
        assert_eq!(conflicts.len(), 1);
        let conflict = &conflicts[0];
        assert_eq!(conflict.asset, "infernus.dff");
        // Higher priority wins.
        assert_eq!(conflict.winner(), "ModB");
        assert!(!conflict.ambiguous);
    }

    fn modloader_entry(target: &str) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::ModLoader,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
    }

    fn write_file(path: &Path, contents: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).expect("the test fixture is created before this assertion reads it");
        }
        fs::write(path, contents).expect("the test fixture is created before this assertion reads it");
    }

    fn content_entry_fixture(target: &str) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::Cleo,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
    }

    #[test]
    fn a_large_library_indexes_every_target_and_keeps_the_last_provider()
    {
        const MOD_COUNT: usize = 120;
        const FILES_PER_MOD: usize = 6;
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-large-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut mods = Vec::new();
        for index in 0..MOD_COUNT
        {
            let source = base.join(format!("mod{index:03}"));
            for file in 0..FILES_PER_MOD
            {
                write_file(
                    &source.join("unique").join(format!("{index}-{file}.cfg")),
                    "unique",
                );
            }
            write_file(&source.join("data").join("shared.cfg"), "shared");
            mods.push(IndexedMod {
                id: format!("mod{index:03}"),
                skip_files: Vec::new(),
                source_root: source,
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: ".",
                    target: ".",
                    kind: "direct",
                })],
            });
        }
        let index = build_content_index(&mods);
        assert_eq!(index.entries.len(), MOD_COUNT * FILES_PER_MOD + 1);
        let shared = index
            .entries
            .iter()
            .find(|entry| entry.target.ends_with("shared.cfg"))
            .expect("the shared target is indexed");
        assert_eq!(shared.providers.len(), MOD_COUNT);
        assert_eq!(
            shared.providers.last().expect("providers are listed").as_str(),
            format!("mod{:03}", MOD_COUNT - 1)
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }
