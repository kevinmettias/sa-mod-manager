    use super::{ArchiveBackend, ExtractBudget, PARALLEL_ZIP_TEST_DIRECTORY_MODULUS, PARALLEL_ZIP_TEST_FILE_COUNT, archive_backend, collect_listing_name, ensure_contained_entry, entry_name_hazard, extract_archive_to_directory, extract_zip_to_directory, is_symlink_mode, list_archive_entries_native, missing_7zip_error_for_package, read_package_text_file, seven_zip_extract_error, validate_archive_entry_paths};
    use crate::prelude::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extraction_leaves_out_what_the_operating_system_added()
    {
        // A permanent install, and a run of a mod with no library copy,
        // extract the archive to staging and copy from there; a whole-folder
        // root then deployed `__MACOSX/` resource forks (`._speed.cs`, which
        // CLEO loads as a script) and Finder's metadata into the game.
        let root = test_root("extract_os_metadata");
        let package = root.join("speedo.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/speed.cs", "script"),
                ("CLEO/.DS_Store", "finder"),
                ("__MACOSX/CLEO/._speed.cs", "fork"),
            ],
        );
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("extract");

        assert!(target.join("CLEO").join("speed.cs").is_file());
        assert!(!target.join("__MACOSX").exists(), "no resource forks");
        assert!(!target.join("CLEO").join(".DS_Store").exists(), "no folder metadata");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_icon_from_a_mac_does_not_stop_the_extraction()
    {
        // A Mac folder with a custom icon holds a file named `Icon` plus a
        // carriage return, which Windows cannot create, and Finder adds its
        // resource fork under `__MACOSX/`. Extracting tried to create both and
        // the whole package failed; neither is mod content.
        let root = test_root("extract_mac_icon");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("MyMod/CLEO/a.cs", "script"),
                ("MyMod/Icon\r", ""),
                ("__MACOSX/MyMod/._Icon\r", "fork"),
            ],
        );
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("a Mac folder icon does not stop the extraction");

        assert!(target.join("MyMod").join("CLEO").join("a.cs").is_file());
        assert!(!target.join("__MACOSX").exists());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn rejects_reserved_and_case_colliding_archive_names()
    {
        assert!(entry_name_hazard("CON.txt").is_some());
        assert!(entry_name_hazard("mods/NUL/file.txt").is_some());
        assert!(entry_name_hazard("stream:name").is_some());
        assert!(entry_name_hazard("trailing. ").is_some());
        assert!(entry_name_hazard("modloader/Test/file.txt").is_none());

        let root = test_root("unsafe_names");
        let reserved = root.join("reserved.zip");
        write_zip_package(&reserved, &[("CON.txt", "x")]);
        let err = extract_archive_to_directory(&reserved, &root.join("out-reserved"))
            .expect_err("reserved name is refused")
            .to_string();
        assert!(err.contains("reserved device name"));

        let colliding = root.join("colliding.zip");
        write_zip_package(&colliding, &[("A.txt", "one"), ("a.txt", "two")]);
        let err = extract_archive_to_directory(&colliding, &root.join("out-colliding"))
            .expect_err("case collision is refused")
            .to_string();
        assert!(err.contains("case-colliding"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn a_staging_id_naming_a_folder_above_staging_is_refused()
    {
        // A run extracts an archive-backed mod into `staging/<mod id>`, clearing
        // that folder first with a recursive delete. The id is read from the
        // mod's mod.json, and a hand-edited `..` cleared the whole state folder
        // (journals, backups, profiles); `../..` would clear the game folder.
        let root = test_root("staging_id");
        let journal = root.join(".sa-mod-manager").join("journals").join("run-p-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals folder")).fixture("create the journals folder");
        fs::write(&journal, "version=1\n").fixture("write a journal");
        let package = root.join("mod.zip");
        write_zip_package(&package, &[("CLEO/x.cs", "x")]);

        for id in a_staging_id_naming_a_folder_above_staging_is_refused_cases()
        {
            assert!(
                crate::parsing::extract_archive_to_named_staging(&package, &root, id).is_err(),
                "`{id}` is refused"
            );
            assert!(journal.is_file(), "the state folder is kept after `{id}`");
        }
        let staged = crate::parsing::extract_archive_to_named_staging(&package, &root, "mod")
            .fixture("a plain id extracts");
        assert!(staged.join("CLEO").join("x.cs").is_file());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    /// Cases for `a_staging_id_naming_a_folder_above_staging_is_refused`, declared apart from the logic that reads them.
    fn a_staging_id_naming_a_folder_above_staging_is_refused_cases() -> Vec<&'static str>
    {
        return vec!["..", "../..", "a/../..", "a/b", ""];
    }
    #[test]
    fn entries_that_reach_the_same_file_by_another_spelling_are_refused()
    {
        // `./b.txt` and `b.txt`, `a//b.txt` and `a/b.txt`, and `Ä.txt` and
        // `ä.txt` are one file on NTFS. Parallel workers extracting both
        // would truncate and write it through separate handles, leaving a mix
        // of the two that import then records as authoritative.
        let root = test_root("respelled_names");
        for (index, pair) in [
            [("./b.txt", "one"), ("b.txt", "two")],
            [("a//b.txt", "one"), ("a/b.txt", "two")],
            [("Ä.txt", "one"), ("ä.txt", "two")],
        ]
        .iter()
        .enumerate()
        {
            let package = root.join(format!("pair-{index}.zip"));
            write_zip_package(&package, pair);
            let err = extract_archive_to_directory(&package, &root.join(format!("out-{index}")))
                .expect_err("two spellings of one file are refused")
                .to_string();
            assert!(err.contains("case-colliding"), "{pair:?}: {err}");
        }
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn two_spellings_of_one_folder_extract_as_that_folder()
    {
        // A zip packed on Linux can hold `CLEO/` and `cleo/` as two folder
        // entries. Windows merges them into one folder, and the same files
        // without the folder entries extracted fine, but the folder entries
        // alone made the archive refused as ambiguous.
        let root = test_root("folder_spellings");
        let package = root.join("folders.zip");
        {
            let file = fs::File::create(&package).fixture("create the zip");
            let mut zip = zip::ZipWriter::new(file);
            let options = SimpleFileOptions::default();
            zip.add_directory("Mod/CLEO/", options).fixture("add CLEO/");
            zip.add_directory("Mod/cleo/", options).fixture("add cleo/");
            zip.start_file("Mod/CLEO/first.cs", options).fixture("start first.cs");
            zip.write_all(b"first").fixture("write first.cs");
            zip.start_file("Mod/cleo/second.cs", options).fixture("start second.cs");
            zip.write_all(b"second").fixture("write second.cs");
            zip.finish().fixture("finish the zip");
        }
        let target = root.join("out");

        extract_archive_to_directory(&package, &target).fixture("two spellings of a folder extract");

        let extracted = |name: &str| {
            return ["CLEO", "cleo"].iter().any(|folder| target.join("Mod").join(folder).join(name).is_file());
        };
        assert!(extracted("first.cs") && extracted("second.cs"), "both scripts are extracted");
        let clash = root.join("clash.zip");
        write_zip_package(&clash, &[("Mod/CLEO/", ""), ("Mod/cleo", "a file")]);
        let err = extract_archive_to_directory(&clash, &root.join("out-clash"))
            .expect_err("a file spelled like a folder is still refused")
            .to_string();
        assert!(err.contains("case-colliding"), "{err}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }



    #[test]
    fn a_seven_zip_listing_marks_its_folders()
    {
        // 7-Zip states a folder with `Folder = +` (zip, rar) or a `D` in the
        // attribute letters (7z). The listing's names are checked for two
        // spellings of one entry before extraction, so a folder must be told
        // from a file there too. A file's attribute value can carry a hex mode
        // with a `D` digit after the letters, which is not a folder mark.
        let mut names = Vec::new();
        for line in a_seven_zip_listing_marks_its_folders_cases()
        {
            collect_listing_name(line, &mut names);
        }

        assert_eq!(
            names,
            ["Mod/", "Mod\\CLEO/", "Mod\\cleo/", "Mod\\CLEO\\first.cs", "Mod\\cleo\\second.cs"],
        );
        let package = Path::new("folders.7z");
        assert!(validate_archive_entry_paths(package, names.iter().map(String::as_str)).is_ok());
    }


    /// Cases for `a_seven_zip_listing_marks_its_folders`, declared apart from the logic that reads them.
    fn a_seven_zip_listing_marks_its_folders_cases() -> Vec<&'static str>
    {
        return vec!["Path = Mod", "Attributes = D", "Path = Mod\\CLEO", "Folder = +", "Attributes = DvPUM 41A40000", "Path = Mod\\cleo", "Folder = +", "Path = Mod\\CLEO\\first.cs", "Folder = -", "Attributes =  81ED0000", "Path = Mod\\cleo\\second.cs", "Attributes = AvPM 81A40000",];
    }
    #[test]
    fn zip_archives_are_listed_read_and_extracted_without_external_tools()
    {
        let root = test_root("native_zip");
        let package = root.join("package.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Install with Mod Loader."),
                ("modloader/Test/file.txt", "payload"),
            ],
        );

        let entries = list_archive_entries_native(&package).fixture("the test fixture is created before this assertion reads it").fixture("the test fixture is created before this assertion reads it");
        let readme = read_package_text_file(&package, "README.txt", SAMPLE_READ_LIMIT)
            .fixture("the test fixture is created before this assertion reads it")
            .fixture("the test fixture is created before this assertion reads it");
        let target = root.join("extract");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        assert!(entries.iter().any(|entry| entry.path == "README.txt"));
        assert!(readme.contains("Mod Loader"));
        assert_eq!(
            fs::read_to_string(target.join("modloader").join("Test").join("file.txt")).fixture("the test fixture is created before this assertion reads it"),
            "payload"
        );
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_zip_with_backslash_separators_can_be_read_by_its_listed_path()
    {
        // Windows PowerShell 5.1 Compress-Archive stores `Mod\README.txt`.
        // The listing normalizes that to `Mod/README.txt`; reading the file
        // by its listed path must find the entry, or install instructions and
        // plugin headers in subfolders are silently skipped.
        let root = test_root("zip_backslash_names");
        let package = root.join("package.zip");
        write_zip_package(&package, &[("Mod\\README.txt", "Install with Mod Loader.")]);

        let entries = list_archive_entries_native(&package).fixture("list").fixture("native zip");
        assert!(entries.iter().any(|entry| entry.path == "Mod/README.txt"));
        let readme = read_package_text_file(&package, "Mod/README.txt", SAMPLE_READ_LIMIT)
            .fixture("read")
            .fixture("the listed entry is readable");
        assert!(readme.contains("Mod Loader"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_7z_entry_named_like_a_switch_is_still_read()
    {
        // 7-Zip parses any argument starting with `-` as a switch. A root
        // readme named `-=README=-.txt` failed as "unsupported switch", and
        // with stderr discarded the readme was silently ignored.
        let Some(seven_zip) = crate::reporting::find_seven_zip() else {
            return;
        };
        let root = test_root("seven_zip_dash_entry");
        let content = root.join("content");
        fs::create_dir_all(&content).fixture("create fixture");
        fs::write(content.join("-=README=-.txt"), "Install with Mod Loader.").fixture("write fixture");
        let package = root.join("package.7z");
        let status = std::process::Command::new(&seven_zip)
            .current_dir(&content)
            .args(["a", "-t7z", "--"])
            .arg(&package)
            .arg("-=README=-.txt")
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run 7-Zip");
        assert!(status.success(), "build the fixture archive");

        let readme = read_package_text_file(&package, "-=README=-.txt", SAMPLE_READ_LIMIT)
            .fixture("read")
            .fixture("a dash-named entry is read, not parsed as a switch");
        assert!(readme.contains("Mod Loader"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn extraction_enforces_total_byte_budget()
    {
        let root = test_root("zip_byte_budget");
        let package = root.join("big.zip");
        let payload = "x".repeat(SAMPLE_PAYLOAD_BYTES);
        write_zip_package(&package, &[("data/file.bin", payload.as_str())]);

        let budget = ExtractBudget::with_limits(SAMPLE_BUDGET_BYTES, SAMPLE_BUDGET_ENTRIES);
        let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
            .unwrap_err()
            .to_string();

        assert!(err.contains("extraction limit"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn extraction_enforces_entry_count_budget()
    {
        let root = test_root("zip_entry_budget");
        let package = root.join("many.zip");
        write_zip_package(&package, &[("left.txt", "a"), ("right.txt", "b")]);

        let budget = ExtractBudget::with_limits(SAMPLE_LARGE_BUDGET_BYTES, 1);
        let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
            .unwrap_err()
            .to_string();

        assert!(err.contains("extraction limit"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn symlink_modes_are_detected_and_regular_modes_are_not()
    {
        // Extraction skips any entry whose unix mode marks it a symlink (S_IFLNK),
        // the bits real unix archivers set on link entries.
        assert!(is_symlink_mode(Some(MODE_SYMLINK)));
        assert!(!is_symlink_mode(Some(MODE_REGULAR))); // regular file
        assert!(!is_symlink_mode(Some(MODE_DIRECTORY))); // directory
        assert!(!is_symlink_mode(None)); // no unix mode recorded
    }




    #[test]
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths()
    {
        let package = Path::new("mod.7z");
        // Safe relative paths pass.
        for safe in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases()
        {
            assert!(ensure_contained_entry(safe, package).is_ok(), "{safe}");
        }
        // Traversal, absolute, and drive-qualified paths are refused.
        for unsafe_path in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2()
        {
            let err = ensure_contained_entry(unsafe_path, package)
                .unwrap_err()
                .to_string();
            assert!(err.contains("unsafe entry path"), "{unsafe_path}: {err}");
        }
    }



    /// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases() -> Vec<&'static str>
    {
        return vec!["modloader/Test/file.txt", "CLEO/script.cs", "readme.txt", "a/b/c.dat",];
    }

    /// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
    fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2() -> Vec<&'static str>
    {
        return vec!["../escape.txt", "modloader/../../escape.txt", "/etc/passwd", r"C:\Windows\system32\evil.dll", r"..\..\outside.txt",];
    }
    #[test]
    fn nested_archives_are_recursively_extracted_and_removed()
    {
        let root = test_root("zip_nested");
        let mut inner_bytes = Vec::new();
        {
            let mut inner = zip::ZipWriter::new(io::Cursor::new(&mut inner_bytes));
            inner
                .start_file("modloader/inner.txt", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            inner.write_all(b"nested payload").fixture("the test fixture is created before this assertion reads it");
            inner.finish().fixture("the test fixture is created before this assertion reads it");
        }

        let package = root.join("outer.zip");
        {
            let file = fs::File::create(&package).fixture("the test fixture is created before this assertion reads it");
            let mut outer = zip::ZipWriter::new(file);
            outer
                .start_file("outer.txt", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            outer.write_all(b"outer payload").fixture("the test fixture is created before this assertion reads it");
            outer
                .start_file("inner.zip", SimpleFileOptions::default())
                .fixture("the test fixture is created before this assertion reads it");
            outer.write_all(&inner_bytes).fixture("the test fixture is created before this assertion reads it");
            outer.finish().fixture("the test fixture is created before this assertion reads it");
        }

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        assert!(target.join("outer.txt").exists());
        assert!(target.join("modloader").join("inner.txt").exists());
        assert!(!target.join("inner.zip").exists());
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_nested_archives_do_not_overwrite_each_other()
    {
        // `HD.zip` and `SD.zip` are alternatives with the same paths. Both
        // were extracted into one folder, so only the last one's file
        // survived and the choice between them was lost.
        let root = test_root("zip_nested_siblings");
        let hd = zip_bytes(&[("modloader/Car/vehicles.txd", b"hd")]);
        let sd = zip_bytes(&[("modloader/Car/vehicles.txd", b"sd")]);
        let package = root.join("outer.zip");
        let outer = zip_bytes(&[("HD.zip", &hd), ("SD.zip", &sd)]);
        fs::write(&package, outer).fixture("write package");

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract");

        let car = |variant: &str| {
            return fs::read(target.join(variant).join("modloader").join("Car").join("vehicles.txd"))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|err| panic!("{variant} variant survives: {err}"));
        };
        assert_eq!(car("HD"), b"hd");
        assert_eq!(car("SD"), b"sd");
        assert!(!target.join("HD.zip").exists() && !target.join("SD.zip").exists());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_nested_archive_never_overwrites_a_file_of_the_outer_package()
    {
        let root = test_root("zip_nested_overlap");
        let inner = zip_bytes(&[("readme.txt", b"inner readme"), ("modloader/m/a.dff", b"a")]);
        let package = root.join("outer.zip");
        let outer = zip_bytes(&[("readme.txt", b"outer readme"), ("Payload.zip", &inner)]);
        fs::write(&package, outer).fixture("write package");

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract");

        assert_eq!(
            fs::read(target.join("readme.txt")).fixture("read outer readme"),
            b"outer readme",
            "the outer package's own file is untouched"
        );
        assert_eq!(
            fs::read(target.join("Payload").join("readme.txt")).fixture("read inner readme"),
            b"inner readme",
            "the colliding archive keeps its content in its own folder"
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn wrap_archives_use_native_zip_backend_case_insensitively()
    {
        assert_eq!(
            archive_backend(Path::new("package.WRAP")),
            ArchiveBackend::NativeZip
        );
        assert_eq!(
            archive_backend(Path::new("package.7z")),
            ArchiveBackend::SevenZip
        );
    }
