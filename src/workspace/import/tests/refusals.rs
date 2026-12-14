//! Tests that installer payloads and `OpenIV` packages are recognized as packages import refuses.

use super::*;

#[test]
fn openiv_assembly_is_recognized()
{
    let entries = vec![
        PackageEntry {
            path: "assembly.xml".to_string(),
            size: 1,
            is_dir: false,
        },
        PackageEntry {
            path: "content/vehicle.wdr".to_string(),
            size: 1,
            is_dir: false,
        },
    ];
    assert!(is_openiv_package(&entries));
    assert!(!is_openiv_package(&[PackageEntry {
        path: "plugins/Mod.asi".to_string(),
        size: 1,
        is_dir: false,
    }]));
}

pub(super) fn fixture_entry(path: &str) -> PackageEntry
{
    return PackageEntry {
        path: path.to_string(),
        size: 1,
        is_dir: false,
    };
}

#[test]
fn an_installer_must_lack_mod_content_including_media()
{
    // A setup payload with nothing installable stays refused.
    assert!(is_installer_payload(&[
        fixture_entry("Setup.exe"),
        fixture_entry("license.txt"),
    ]));
    // A bundled game executable beside audio content is a mod package, not
    // an installer.
    assert!(!is_installer_payload(&[
        fixture_entry("to SA folder/gta_sa.exe"),
        fixture_entry("to modloader/Sounds/bank_001.wav"),
    ]));
    assert!(!is_installer_payload(&[
        fixture_entry("Setup.exe"),
        fixture_entry("data/vehicle.dds"),
    ]));
}

#[test]
fn installer_only_payload_is_refused_but_installer_plus_mod_content_is_not()
{
    let entry = |path: &str| PackageEntry {
        path: path.to_string(),
        size: 0,
        is_dir: false,
    };
    assert!(is_installer_payload(&[
        entry("10034-dyrki-ot-pul.exe"),
        entry("10034-dyrki-ot-pul.mmrc"),
    ]));
    assert!(!is_installer_payload(&[
        entry("setup.exe"),
        entry("Readme (or die).txt"),
        entry("mod/CLEO/script.cs"),
    ]));
    assert!(!is_installer_payload(&[entry("modloader/Example/a.dff")]));
}

#[cfg(windows)]
#[test]
fn a_folder_package_that_reaches_out_through_a_junction_is_refused()
{
    // A mod folder whose textures sit in a junctioned folder was imported
    // without them: the copy into the library walked past the junction,
    // so the car deployed with no textures and nothing said so. A run
    // refuses a source that reaches outside its tree through a link; the
    // import now refuses it the same way, naming the link, and keeps
    // nothing.
    let root = test_root("import_junction");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("Cars");
    let car = package.join("modloader").join("cars");
    fs::create_dir_all(&car).fixture("create fixture");
    fs::write(car.join("car.dff"), b"car").fixture("write fixture");
    let shared = root.join("shared-textures");
    fs::create_dir_all(&shared).fixture("create fixture");
    fs::write(shared.join("car.txd"), b"textures").fixture("write fixture");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(car.join("textures"))
        .arg(&shared)
        .stdout(std::process::Stdio::null())
        .status()
        .fixture("run mklink");
    assert!(status.success(), "create the junction");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let imported =
        import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep);

    // `remove_dir` takes the junction away without touching its target.
    fs::remove_dir(car.join("textures")).fixture("remove the junction");
    let refusal = imported.err().map_or_else(String::new, |err| err.to_string());
    assert!(refusal.contains("textures"), "the refusal names the link: {refusal}");
    let library = state_directory(&game_root).join("library").join("cars");
    assert!(!library.join("source").exists(), "nothing half-copied is kept");
    assert!(
        !state_directory(&game_root).join("mods").join("cars").join("mod.json").exists(),
        "no mod config for a refused import"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
