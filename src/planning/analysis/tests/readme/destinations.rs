//! Tests for the game folder a readme line is read to name as its destination.

use super::super::super::has_game_root_mention;
use super::*;

#[test]
fn main_qualified_folder_names_the_game_root()
{
    assert!(has_game_root_mention(
        "put addonspawner asi and the addonspawner folder in the main gta v folder",
        &[],
    ));
    assert!(has_game_root_mention(
        "copy the files into the main game directory",
        &[],
    ));
    assert!(!has_game_root_mention(
        "put the replacement files in the main mods folder",
        &[],
    ));
    // Only the game's package knows which other folders are inside the game.
    let into_the_crates = "put the replacement files in the main crates folder";
    assert!(has_game_root_mention(into_the_crates, &["data".to_string()]));
    assert!(!has_game_root_mention(into_the_crates, &["crates".to_string()]));
}

#[test]
fn an_absolute_readme_path_on_the_next_line_becomes_the_target()
{
    let root = test_root("absolute_target");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("car.zip");
    write_zip_package(
        &package,
        &[
            (
                "Car/ReadMe.txt",
                "copy miura folder to
x:/Grand Theft Auto V/update/x64/dlcpacks
",
            ),
            ("Car/miura/dlc.rpf", "dlc"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .expect("the wrapped instruction is parsed");
    assert!(
        copy.source
            .as_deref()
            .is_some_and(|source| source.ends_with("miura")),
        "source is the named folder: {:?}",
        copy.source
    );
    assert_eq!(
        copy.target.as_deref(),
        Some("update/x64/dlcpacks/miura"),
        "the install-name alias and drive letter are stripped and the named folder kept"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_normalizes_weird_formatting_and_fuzzy_root_targets()
{
    let root = test_root("readme_weird_formatting");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write game executable");
    let package = root.join("root-asi.zip");
    write_zip_package(
        &package,
        &[
            (
                "README.txt",
                "INSTALLATION:\n* DRAG-and-DROP the ASI files -> the folder where gta_sa.exe is.",
            ),
            ("plugin/limit_adjuster.asi", "asi"),
            ("plugin/limit_adjuster.ini", "ini"),
        ],
    );

    let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    let [instruction] = report.readme_instructions.as_slice() else {
        panic!("expected one readme instruction, got {}", report.readme_instructions.len());
    };
    assert_eq!(instruction.source.as_deref(), Some("plugin"));
    assert_eq!(instruction.target.as_deref(), Some("."));
    assert!(instruction.normalized_text.contains("drag and drop"));
    assert!(instruction.normalized_text.contains("gta sa exe"));
    assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "plugin");
    assert_eq!(operation.target_root, root);
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn the_game_name_names_the_install_folder_but_a_subfolder_does_not()
{
    let aliases = super::super::super::game_name_aliases("GTA IV / EFLC");
    assert_eq!(aliases, vec!["gta iv".to_string(), "eflc".to_string()]);
    let words = super::super::super::readme::InstallRootWords { aliases, folders: Vec::new() };
    assert!(super::super::super::has_install_folder_name(
        "copy the contents of data in your gta iv",
        &words
    ));
    assert!(
        !super::super::super::has_install_folder_name(r"copy the contents of data to gta iv\modloader", &words),
        "a path after the game name names a subfolder, not the root"
    );
    assert!(!super::super::super::has_install_folder_name("copy the contents to the mods folder", &words));
}

#[test]
fn a_url_is_not_read_as_an_install_destination()
{
    let normalized = super::super::super::normalize_readme_line(
        "Download: https://example.com/modloader-priority-tutorial",
    );
    assert!(
        !normalized.contains("modloader"),
        "URL words are links, not destinations: {normalized}"
    );
    assert!(normalized.contains("download"));
}

#[test]
fn a_readme_step_goes_where_its_own_line_says()
{
    // "2. Copy the \"data\" folder to your GTA SA directory." read its
    // destination from the whole paragraph, where a CLEO folder named by
    // another step (or a "Requires CLEO 4." line) outranked the game
    // folder the line itself names, so `data` and `modloader` were copied
    // into CLEO/. An unquoted step read its payload the same way, taking
    // the folder the first step names. A line that names no destination of
    // its own still reads it from the paragraph ("from the Extras folder"
    // / "into your CLEO folder.").
    let root = test_root("readme_step_target");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let with_data = ["Pack/CLEO/a.cs", "Pack/data/c.dat", "Pack/modloader/PackML/b.dff"];
    for (name, readme, payload) in readme_step_cases(&with_data)
    {
        let package = root.join(name);
        let mut entries: Vec<(&str, &str)> = payload.iter().map(|path| (*path, "payload")).collect();
        entries.push(("Pack/readme.txt", readme));
        write_zip_package(&package, &entries);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let into_cleo: Vec<&str> = plan
            .operations
            .iter()
            .filter(|operation| operation.target_root == root.join("CLEO"))
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert_eq!(into_cleo, vec!["Pack/CLEO"], "{name}: only the CLEO folder goes into CLEO");
        let cleo_elsewhere = plan
            .operations
            .iter()
            .any(|operation| operation.source_root == "Pack/CLEO" && operation.target_root != root.join("CLEO"));
        assert!(!cleo_elsewhere, "{name}: the CLEO folder goes nowhere else");
    }
    let wrapped = root.join("Wrapped.zip");
    write_zip_package(
        &wrapped,
        &[
            ("Pack/Extras/x.cs", "x"),
            ("Pack/Main/m.asi", "m"),
            ("Pack/readme.txt", "How to install:\nCopy the files from the \"Extras\" folder\ninto your CLEO folder."),
        ],
    );
    let report = analyze_package(&wrapped, &root)
        .expect("the test fixture is created before this assertion reads it");
    let extras = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.source.as_deref() == Some("Pack/Extras"))
        .and_then(|instruction| instruction.target.as_deref());
    assert_eq!(extras, Some("CLEO"), "a wrapped destination still applies");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

/// The README forms the fixture parses: zip name, readme text and the package
/// payload it lists.
pub(in crate::planning::analysis::tests) fn readme_step_cases<'a>(
with_data: &[&'a str],
) -> Vec<(&'static str, &'static str, Vec<&'a str>)>
{
return vec![
    (
    "Steps.zip",
    "How to install:\n1. Copy the \"CLEO\" folder to your GTA SA directory.\n2. Copy the \"data\" folder to your GTA SA directory.\n3. Copy the \"modloader\" folder to your GTA SA directory.",
    with_data.to_vec(),
    ),
    (
    "Required.zip",
    "How to install:\nCopy the \"data\" folder to your GTA SA directory.\nRequires CLEO 4.",
    with_data.to_vec(),
    ),
    (
    "Unquoted.zip",
    "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
    ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
    ),
    (
    "Portuguese.zip",
    "Instala\u{e7}\u{e3}o:\nCopie a pasta modloader para a pasta do jogo.\nCopie a pasta CLEO para a pasta do jogo.",
    ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
    ),
    (
    "Spanish.zip",
    "Instalacion:\nCopia la carpeta CLEO en la carpeta del juego.\nCopia la carpeta data en la carpeta del juego.",
    with_data.to_vec(),
    ),
];
}

#[test]
fn a_readme_sentence_wrapped_before_its_destination_keeps_it()
{
    // "Copy the files from the \"data\" folder" / "to your modloader
    // folder." is one sentence wrapped before its destination. Only a line
    // ending in a connector ("… folder to") was joined to the next, so the
    // destination was read from the paragraph, where the CLEO step beside
    // it won: the data folder was copied into CLEO/. A finished sentence
    // followed by one that starts with "To" is still two sentences.
    let root = test_root("readme_wrapped_destination");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("Wrapped.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/data/x.dat", "x"),
            ("Pack/CLEO/a.cs", "a"),
            (
                "Pack/readme.txt",
                "Installation:\nCopy the files from the \"data\" folder\nto your modloader folder.\nCopy the \"CLEO\" folder to your game folder.\nTo uninstall, delete them.",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let target_of = |source: &str| {
        return report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref() == Some(source))
            .and_then(|instruction| instruction.target.clone());
    };
    assert_eq!(target_of("Pack/data").as_deref(), Some("modloader"), "the wrapped destination applies");
    assert_eq!(target_of("Pack/CLEO").as_deref(), Some("CLEO"), "the next step keeps its own");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
