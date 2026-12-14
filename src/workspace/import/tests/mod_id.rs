//! Tests of the mod id an import uses: Cyrillic names, ids kept from an earlier reading, and refusing a different package's id.

use super::*;

#[test]
fn a_different_package_with_the_same_safe_id_does_not_replace_the_first()
{
    // Names in a script ids cannot read keep only their ASCII part, so
    // `Αυτοκίνητα v2` and `Όπλα v2` are both `v2`; a second, different
    // mod must not be imported over the first as its "update".
    let root = test_root("import_id_collision");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let cars = root.join("Αυτοκίνητα v2");
    fs::create_dir_all(cars.join("modloader").join("cars")).expect("create fixture");
    fs::write(cars.join("modloader").join("cars").join("car.dff"), b"car").expect("write fixture");
    let guns = root.join("Όπλα v2");
    fs::create_dir_all(guns.join("modloader").join("guns")).expect("create fixture");
    fs::write(guns.join("modloader").join("guns").join("gun.dff"), b"gun").expect("write fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(
        &cars,
        &options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
    .expect("import the first mod");
    let error = import_package_with_options(
        &guns,
        &options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
        .expect_err("a different package must not take over the first mod's id");
    // The way out is the import command's own flag: `--as` is no flag of
    // it, so following the refusal's advice failed with "unexpected
    // argument".
    assert!(
        error.to_string().contains("--as-id <id>") && error.to_string().contains("--as-id v2"),
        "the refusal names the way out: {error}"
    );

    let library = state_directory(&game_root).join("library").join("v2").join("source");
    assert!(
        library.join("modloader").join("cars").join("car.dff").is_file(),
        "the first mod's library source is untouched"
    );
    assert!(!library.join("modloader").join("guns").exists());

    // Re-importing the same package is still an update of that mod.
    import_package_with_options(
        &cars,
        &options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
    .expect("re-import the first mod");
    remove_directory_if_exists(&root).expect("remove fixture");
}

#[test]
fn packages_named_in_cyrillic_import_as_mods_of_their_own()
{
    // Every fully Cyrillic name had the id `unnamed`, so a second such
    // package was refused until it was given an --as-id by hand. Each now
    // reads as its own id; a mod imported as `unnamed` before is still
    // updated by a re-import of its own package, not copied beside it.
    let root = test_root("import_cyrillic_ids");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let package = |name: &str, folder: &str| {
        let path = root.join(name);
        fs::create_dir_all(path.join("modloader").join(folder)).expect("create fixture");
        fs::write(path.join("modloader").join(folder).join("model.dff"), b"dff").expect("write fixture");
        return path;
    };
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let import = |path: &Path, as_id: Option<&str>| {
        return import_package_with_options_as(ImportRequest {
            package: path,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id,
        });
    };

    let cars = package("Машины", "cars");
    let guns = package("Оружие", "guns");
    import(&cars, None).expect("import the first mod");
    import(&guns, None).expect("a second Cyrillic name is a mod of its own");
    let library = state_directory(&game_root).join("library");
    assert!(library.join("mashiny").join("source").is_dir(), "the cars keep an id of their own");
    assert!(library.join("oruzhie").join("source").is_dir(), "the guns keep an id of their own");

    let earlier = package("Старое", "old");
    import(&earlier, Some("unnamed")).expect("a mod imported under the id an earlier version gave it");
    import(&earlier, None).expect("re-import it");
    assert!(!library.join("staroe").exists(), "the re-import is no second copy");
    assert!(library.join("unnamed").join("source").is_dir(), "the earlier mod is updated");
    remove_directory_if_exists(&root).expect("remove fixture");
}

#[test]
fn the_id_an_import_uses_is_the_one_the_ui_looks_up()
{
    // The UI found a reviewed package's mod by today's reading of its
    // name, but an import of a package whose mod was kept under the id an
    // earlier version gave it (`unnamed`) updates that mod: approving the
    // review or accepting a readme proposal then looked in the wrong
    // place ("import this package to the library first").
    let root = test_root("import_id_lookup");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let earlier = root.join("Старое");
    fs::create_dir_all(earlier.join("modloader").join("old")).expect("create fixture");
    fs::write(earlier.join("modloader").join("old").join("model.dff"), b"dff").expect("write fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    assert_eq!(import_mod_id(&game_root, &earlier), "staroe", "a new package reads as itself");
    import_package_with_options_as(ImportRequest {
        package: &earlier,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some("unnamed"),
    })
    .expect("a mod imported under the id an earlier version gave it");

    assert_eq!(import_mod_id(&game_root, &earlier), "unnamed", "its mod is the one an import updates");
    remove_directory_if_exists(&root).expect("remove fixture");
}

#[test]
fn package_identity_keeps_folder_dots_and_ignores_case_and_separators()
{
    let name = |text: &str| package_identity_name(Path::new(text));
    assert_ne!(name("D:/mods/HD.Weapons"), name("D:/mods/HD.Vehicles"));
    assert_ne!(name("D:/mods/Машины.7z"), name("D:/mods/Оружие.7z"));
    assert_eq!(name("D:/mods/My Mod.zip"), name("E:/downloads/my_mod.zip"));
    assert_eq!(name("D:/mods/SkyGfx.7z"), name("D:/mods/SkyGfx"));
}
