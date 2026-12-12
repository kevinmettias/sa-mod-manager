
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
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the shared target is indexed");
        assert_eq!(shared.providers.len(), MOD_COUNT);
        assert_eq!(
            shared.providers.last().fixture("providers are listed").as_str(),
            format!("mod{:03}", MOD_COUNT - 1)
        );
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn targets_differing_only_in_non_ascii_case_are_one_conflict()
    {
        // NTFS folds case beyond ASCII, so `Äpfel.txt` and `äpfel.txt` are one
        // file: a run copies both mods there and the later one wins, as its
        // destination key (Unicode lowercase) says. The index folded only
        // ASCII and listed two unrelated files, hiding the conflict.
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-unicode-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("data").join("\u{c4}pfel.txt"), "a");
        write_file(&b.join("data").join("\u{e4}pfel.txt"), "b");
        let mods: Vec<IndexedMod> = [("a", &a), ("b", &b)]
            .into_iter()
            .map(|(id, source)| IndexedMod {
                id: id.to_string(),
                skip_files: Vec::new(),
                source_root: source.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
            })
            .collect();

        let index = build_content_index(&mods);

        assert_eq!(index.conflict_count(), 1, "one file under two spellings");
        assert_eq!(index.entries[0].providers, vec!["a".to_string(), "b".to_string()]);
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    fn write_file(path: &Path, contents: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        fs::write(path, contents).fixture("the test fixture is created before this assertion reads it");
    }
