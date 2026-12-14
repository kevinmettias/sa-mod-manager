//! Tests of install-root validation for manual edits and accepted readme proposals.

use crate::prelude::FixtureValue;
use super::super::library::validate_install_root;
use crate::planning::{readme_copy_install_root, ReadmeCopyInstallRoot};
use crate::prelude::*;
use super::*;

#[test]
fn install_root_validation_rejects_escapes_and_empties()
{
    let valid = ModInstallRootJson {
        source: "files/CLEO".to_string(),
        target: "CLEO".to_string(),
        kind: "cleo".to_string(),
        enabled: true,
        optional: false,
    };
    assert!(validate_install_root(&valid).is_ok());

    let empty_source = ModInstallRootJson {
        source: "   ".to_string(),
        ..valid.clone()
    };
    assert!(validate_install_root(&empty_source).is_err());

    let escaping_source = ModInstallRootJson {
        source: "../evil".to_string(),
        ..valid.clone()
    };
    assert!(validate_install_root(&escaping_source).is_err());

    let escaping_target = ModInstallRootJson {
        target: "../../outside".to_string(),
        ..valid.clone()
    };
    assert!(validate_install_root(&escaping_target).is_err());
}

#[test]
fn readme_accept_root_is_validated_like_manual_edits()
{
    // A well-formed readme copy yields a root that passes validation.
    let game_root = test_root("accept-readme-validated");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    let good = readme_copy_install_root(ReadmeCopyInstallRoot {
        source: "files/CLEO",
        target: "CLEO",
        package_id: "gravity_fix",
        game_root: &game_root,
    });
    assert!(validate_install_root(&good).is_ok());
    // A traversal source survives normalize_path but is rejected by the same
    // check the manual editor uses, so accept and edit stay consistent.
    let escaping = readme_copy_install_root(ReadmeCopyInstallRoot {
        source: "../../evil",
        target: "CLEO",
        package_id: "gravity_fix",
        game_root: &game_root,
    });
    assert!(validate_install_root(&escaping).is_err());
    // "Copy the files into gta3.img" goes into the mod's own ModLoader
    // folder; it was classed as game-root content and installed at `.`.
    let img = readme_copy_install_root(ReadmeCopyInstallRoot {
        source: "models",
        target: crate::planning::PACKAGE_GTA3_IMG_TARGET,
        package_id: "vehicle",
        game_root: &game_root,
    });
    assert_eq!(
        img.target,
        format!("modloader/{}/gta3.img", crate::settings::modloader_folder_name("vehicle"))
    );
    assert_eq!(img.kind, "modloader");
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}
