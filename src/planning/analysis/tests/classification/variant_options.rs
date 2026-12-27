//! Tests for variant folders offered as options: versions, resolutions, architectures, tiers and conditional folders.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn the_build_for_the_games_own_bitness_installs_without_a_choice()
{
    // A plugin shipped as `x86/` and `x64/` builds was one open choice:
    // nothing installed until the user picked the build, though only
    // one can run in the game. The build matching the game's executable
    // now installs; the other stays an offered option.
    let root = test_root("architecture_builds");
    for (executable, own, other) in [("gta_sa.exe", "x86", "x64"), ("GTA5.exe", "x64", "x86")]
    {
        let game = root.join(executable);
        fs::create_dir_all(&game).expect("the test fixture is created before this assertion reads it");
        fs::write(game.join(executable), b"exe").expect("the test fixture is created before this assertion reads it");
        let package = root.join(format!("{executable}.zip"));
        write_zip_package(
            &package,
            &[("Pack/x86/MyMod.asi", "32-bit"), ("Pack/x64/MyMod.asi", "64-bit")],
        );
        let report = analyze_package(&package, &game)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(sources, vec![format!("Pack/{own}").as_str()], "{executable}: its own build installs");
        assert!(
            report.option_groups.contains(&format!("Pack/{other}")),
            "{executable}: the other build is still offered: {:?}",
            report.option_groups
        );
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn sibling_resolution_folders_are_mutually_exclusive_options()
{
    let root = test_root("variant_resolution_folders");
    let package = root.join("variants.zip");
    write_zip_package(
        &package,
        &[
            ("720p/My Mod/data/fonts.dat", "small"),
            ("1080p/My Mod/data/fonts.dat", "large"),
        ],
    );

    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(report.option_groups.contains(&"720p".to_string()));
    assert!(report.option_groups.contains(&"1080p".to_string()));
    assert!(
        report
            .context_hints
            .iter()
            .any(|hint| hint.contains("mutually exclusive variant folders"))
    );

    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert!(
        plan.operations.is_empty(),
        "a choice between variants must not install every variant"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn sibling_runtime_versions_are_one_family_but_unrelated_folders_are_not()
{
    assert_eq!(
        variant_family_key("AsiVersion", &[]),
        variant_family_key("WrapperVersion", &[])
    );
    assert_eq!(
        variant_family_key("Loadscreens 2K Definitive", &[]),
        variant_family_key("Loadscreens 4K Definitive", &[])
    );
    assert!(variant_family_key("models", &[]).is_none());
    assert!(variant_family_key("Proper Fixes", &[]).is_none());
}

#[test]
fn goal_and_quantity_tiers_are_one_family()
{
    let less = variant_family_key("For Less Mods", &[]);
    let more = variant_family_key("For More Mods", &[]);
    assert_eq!(less, more);
    let low_quantity = variant_family_key("0,1x traffic", &[]);
    let high_quantity = variant_family_key("5x traffic 5x peds", &[]);
    assert_eq!(low_quantity, high_quantity);
    assert_eq!(low_quantity, variant_family_key("Stock Traffic (Means Gta base)", &[]));
    let default_density = variant_family_key("Default Trash Density", &[]);
    assert_eq!(default_density, variant_family_key("More Trash Density", &[]));
    assert_eq!(default_density, variant_family_key("Remove All Trash", &[]));
}

#[test]
fn manual_install_and_tool_installer_are_one_delivery_choice()
{
    let manual = variant_family_key("Manual install", &[]);
    assert_eq!(manual, variant_family_key("OIV installer", &[]));
    assert_eq!(manual, Some("kind:install-mode".to_string()));
    assert!(variant_family_key("Screenshots", &[]).is_none());
}

#[test]
fn detected_option_sources_lists_optional_folders()
{
    let root = test_root("detected_options");
    let package = root.join("options");
    fs::create_dir_all(package.join("Optional").join("Extra"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(package.join("data"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(package.join("Optional").join("Extra").join("x.txd"), "texture")
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(package.join("data").join("handling.cfg"), "handling")
        .fixture("the test fixture is created before this assertion reads it");
    let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
    assert!(report.option_groups.iter().any(|option| option.to_ascii_lowercase().contains("optional")));
    let sources = detected_option_sources(&report);
    assert!(sources.iter().any(|source| source.to_ascii_lowercase().contains("optional")));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

/// One fixture archive and the option-group suffixes it must offer.
pub(in crate::planning::analysis::tests) struct VersionOptionCase<'a>
{
    pub(in crate::planning::analysis::tests) root_name: &'a str,
    pub(in crate::planning::analysis::tests) executable: &'a str,
    pub(in crate::planning::analysis::tests) package: &'a str,
    pub(in crate::planning::analysis::tests) entries: &'a [(&'a str, &'a str)],
    pub(in crate::planning::analysis::tests) expected: &'a [&'a str],
}

/// Each fixture archive and the option-group suffixes it must offer.
pub(in crate::planning::analysis::tests) const SAMPLE_VERSION_OPTION_CASES: [VersionOptionCase<'static>; 2] = [
    VersionOptionCase {
        root_name: "enb_delivery_modes",
        executable: "GTAIV.exe",
        package: "enb.zip",
        entries: &[
            ("Injector version/Injector.ini", "config"),
            ("Injector version/enbseries.dll", "runtime"),
            ("Wrapper version/d3d9.dll", "runtime"),
        ],
        expected: &["Injector version", "Wrapper version"],
    },
    VersionOptionCase {
        root_name: "quality_tiers",
        executable: "gta_sa.exe",
        package: "graphics.zip",
        entries: &[
            ("SA DirectX/1 - High/d3d9.dll", "runtime"),
            ("SA DirectX/2 - Medium/d3d9.dll", "runtime"),
            ("SA DirectX/3 - Low/d3d9.dll", "runtime"),
        ],
        expected: &["1 - High", "3 - Low"],
    },
];

#[test]
fn version_folders_are_option_groups()
{
    for case in SAMPLE_VERSION_OPTION_CASES
    {
        let root = test_root(case.root_name);
        fs::write(root.join(case.executable), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join(case.package);
        write_zip_package(&package, case.entries);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        for suffix in case.expected
        {
            assert!(
                options.iter().any(|group| group.ends_with(suffix)),
                "{suffix}: {options:?}"
            );
        }
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
}

#[test]
fn architecture_folders_are_options()
{
    let root = test_root("architecture_folders");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("dll-pack.zip");
    write_zip_package(
        &package,
        &[
            ("DXVK/x64/d3d9.dll", "runtime"),
            ("DXVK/x32/d3d9.dll", "runtime"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    // GTA IV is 32-bit: its own build is no choice, the other stays one.
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.ends_with("x64")),
        "options: {options:?}"
    );
    assert!(
        !options.iter().any(|group| group.ends_with("x32")),
        "options: {options:?}"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn hd_and_sd_versions_are_options()
{
    let root = test_root("hd_sd_options");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("bottles.zip");
    write_zip_package(
        &package,
        &[
            ("Bottles/Mobile/HD Version/bottle.dff", "model"),
            ("Bottles/Mobile/SD Version/bottle.dff", "model"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.ends_with("HD Version")),
        "options: {options:?}"
    );
    assert!(
        options.iter().any(|group| group.ends_with("SD Version")),
        "options: {options:?}"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn conditional_sentence_folders_are_options()
{
    let root = test_root("conditional_folders");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    // A folder package lists its directories, which is what option
    // detection reads; a zip fixture in this test helper lists files only.
    let package = root.join("retexture");
    fs::create_dir_all(package.join("Willowfield/modloader/Willowfield"))
        .fixture("create payload dir");
    fs::write(
        package.join("Willowfield/modloader/Willowfield/ground.dff"),
        b"model",
    )
    .fixture("write payload");
    let conditional = package.join("Willowfield/If you also use 'Other Mod' add this");
    fs::create_dir_all(conditional.join("modloader/Extra"))
        .fixture("create conditional modloader dir");
    fs::write(conditional.join("modloader/Extra/ground.dff"), b"model")
        .fixture("write conditional payload");
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let options = &report.option_groups;
    assert!(
        options
            .iter()
            .any(|group| group.contains("If you also use 'Other Mod' add this")),
        "options: {options:?}"
    );
    assert!(
        !options
            .iter()
            .any(|group| group.contains("modloader/Willowfield")),
        "the main payload is not an alternative: {options:?}"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
