//! Tests of what an import would bring: the places of the files, the options, the texts, and that nothing is written.

use super::*;
use crate::workspace::{PackageOption, import_chosen_options, outline_package};

/// A game, and a mod with a texture, a text and a part that can be left out.
fn game_and_package(name: &str) -> (PathBuf, PathBuf, CommandOptions)
{
    let root = test_root(name);
    let game_root = root.join("game");
    let package = root.join("Wet Roads");
    let files = [
        ("modloader/Wet Roads/road.txd", "road"),
        ("Optional/snow.txd", "snow"),
        ("readme.txt", "Wet Roads\n\nMakes the roads of the city shine after it rained.\n"),
    ];
    fs::create_dir_all(&game_root).expect("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
    for (path, content) in files
    {
        let file = package.join(path);
        fs::create_dir_all(file.parent().expect("a folder")).expect("create fixture");
        fs::write(file, content).expect("write fixture");
    }
    let options = CommandOptions {
        game_root,
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    return (root, package, options);
}

#[test]
fn a_package_is_told_about_before_anything_of_it_is_written()
{
    let (root, package, options) = game_and_package("outline_nothing_written");
    let outline = outline_package(&package, &options, OptionSelection::DeclaredOnly).expect("outline");
    assert_eq!(outline.display.title, "Wet Roads");
    let targets: Vec<&str> = outline.files.iter().filter_map(|file| return file.target.as_deref()).collect();
    assert_eq!(targets, ["modloader/100_wet_roads/road.txd"], "the part that nobody chose stays out");
    let readme = outline.files.iter().find(|file| return file.path == "readme.txt").expect("the text is listed");
    assert_eq!((readme.target.as_deref(), readme.kind.is_none()), (None, true));
    assert_eq!(outline.texts.len(), 1);
    assert!(!outline.is_known);
    assert!(!state_directory(&options.game_root).join("mods").join(&outline.mod_id).exists());
    fs::remove_dir_all(&root).expect("clean up");
}

#[test]
fn what_is_told_about_the_options_is_what_the_import_does()
{
    let (root, package, mut options) = game_and_package("outline_options");
    let first = outline_package(&package, &options, OptionSelection::DeclaredOnly).expect("outline");
    let part = |is_taken: bool| return [PackageOption { source: "Optional".to_string(), files: 1, is_taken, ..PackageOption::default() }];
    assert_eq!(first.options, part(false));
    options.includes.insert("Optional".to_string());
    let chosen = outline_package(&package, &options, OptionSelection::Exactly).expect("outline");
    assert_eq!(chosen.options, part(true));
    let told: BTreeSet<String> = chosen.files.iter().filter_map(|file| return file.target.clone()).collect();
    assert!(told.iter().any(|target| return target.ends_with("snow.txd")), "{told:?}");

    import_chosen_options(&package, &options).expect("import");
    let config_path = state_directory(&options.game_root).join("mods").join(&chosen.mod_id).join("mod.json");
    let config = read_mod_config_json(&config_path).expect("config");
    let kept = crate::planning::IndexedMod {
        id: config.id.clone(),
        source_root: config.source_root.clone().expect("a source"),
        roots: config.install_roots,
        skip_files: Vec::new(),
    };
    let index = crate::planning::build_content_index(&options.game_root, &[kept]);
    let brought: BTreeSet<String> = index.entries.into_iter().map(|entry| return entry.target).collect();
    assert_eq!(brought, told);

    // Taken out again: the choice that the mod remembers does not bring it back.
    options.includes.clear();
    let without = outline_package(&package, &options, OptionSelection::Exactly).expect("outline");
    assert!(without.is_known);
    assert_eq!(without.options, part(false));
    let kept_choice = outline_package(&package, &options, OptionSelection::DeclaredOnly).expect("outline");
    assert_eq!(kept_choice.options, part(true), "without a new choice the old one counts");
    import_chosen_options(&package, &options).expect("import again");
    let config = read_mod_config_json(&config_path).expect("config");
    assert!(config.install_roots.iter().all(|root| return !root.source.contains("Optional")), "the root of the part is gone");
    fs::remove_dir_all(&root).expect("clean up");
}

#[test]
fn each_mod_in_the_folder_of_the_options_is_a_part_of_its_own()
{
    let (root, package, mut options) = game_and_package("outline_parts");
    fs::remove_file(package.join("Optional/snow.txd")).expect("change fixture");
    for path in ["Optional/Snow/modloader/snow/road.txd", "Optional/Fog/modloader/fog/fog.txd", "Optional/Ice/modloader/snow/road.txd"]
    {
        let file = package.join(path);
        fs::create_dir_all(file.parent().expect("a folder")).expect("create fixture");
        fs::write(file, path).expect("write fixture");
    }
    let parts = |options: &CommandOptions| return outline_package(&package, options, OptionSelection::Exactly).expect("outline").options;
    let part = |name: &str, is_taken: bool, alternatives: &[&str]| {
        let alternatives = alternatives.iter().map(|name| return (*name).to_string()).collect();
        return PackageOption { source: name.to_string(), files: 1, is_taken, alternatives };
    };
    // The mod itself brings the same road, so it is one of three to choose from.
    let [fog, ice, snow, dry] = ["Optional/Fog", "Optional/Ice", "Optional/Snow", "modloader/Wet Roads"];
    let expected = |has_snow: bool| {
        return [part(fog, false, &[]), part(ice, false, &[snow, dry]), part(snow, has_snow, &[ice, dry]), part(dry, false, &[ice, snow])];
    };
    assert_eq!(parts(&options), expected(false));
    options.includes.insert(snow.to_string());
    assert_eq!(parts(&options), expected(true));

    // The folders of the game itself are no parts.
    for path in ["Extras/models/road.txd", "Extras/data/road.ide"]
    {
        let file = package.join(path);
        fs::create_dir_all(file.parent().expect("a folder")).expect("create fixture");
        fs::write(file, path).expect("write fixture");
    }
    let named: Vec<String> = parts(&options).into_iter().map(|part| return part.source).filter(|source| return source.starts_with("Extras")).collect();
    assert_eq!(named, ["Extras"]);
    fs::remove_dir_all(&root).expect("clean up");
}

#[test]
fn a_cut_off_download_is_told_in_plain_words()
{
    let (root, _, options) = game_and_package("outline_cut_off");
    let package = root.join("roads.zip");
    fs::write(&package, b"PK\x03\x04 and no more").expect("write fixture");
    let refusal = outline_package(&package, &options, OptionSelection::DeclaredOnly).err().expect("a refusal").to_string();
    assert!(refusal.contains("was not downloaded completely"), "{refusal}");
    fs::remove_dir_all(&root).expect("clean up");
}

#[test]
fn a_package_that_an_import_refuses_is_refused_here_too()
{
    let (root, _, options) = game_and_package("outline_refusal");
    let texts = root.join("Only Texts");
    fs::create_dir_all(&texts).expect("create fixture");
    fs::write(texts.join("readme.txt"), "Download it from the forum.").expect("write fixture");
    let refusal = outline_package(&texts, &options, OptionSelection::DeclaredOnly).err().expect("a refusal");
    assert!(refusal.to_string().contains("no installable content"), "{refusal}");
    fs::remove_dir_all(&root).expect("clean up");
}
