//! Tests that install, config-new and a deploy operation install the authorized plan and the archive a package carries.

use crate::prelude::FixtureValue;

#[test]
fn an_authorized_deployment_installs_the_plan_it_authorized()
{
    // A deploy operation authorizes the plan its preview built, with the
    // mod's stored option choices. `install --operation` then built its
    // plan without them, so it installed a different set of files than
    // the one the owner approved.
    use std::fs;
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-operation-plan-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = root.join("package");
    for (folder, file) in an_authorized_deployment_installs_the_plan_it_authorized_cases()
    {
        fs::create_dir_all(package.join(folder)).fixture("package");
        fs::write(package.join(folder).join(file), b"texture").fixture("payload");
    }
    let config = crate::prelude::state_directory(&game_root)
        .join("mods")
        .join(crate::prelude::package_id(&package))
        .join("mod.json");
    fs::create_dir_all(config.parent().fixture("config dir")).fixture("config dir");
    fs::write(
        &config,
        r#"{"version":1,"id":"package","package":"x","included_options":["Optional HD"],"install_roots":[]}"#,
    )
    .fixture("the mod's stored option choice");
    let proposed = crate::workspace::propose_deploy_operation(
        &game_root,
        &package,
        crate::workspace::OptionSelection::DeclaredOnly,
    )
    .fixture("propose");
    let digest = proposed
        .operation
        .proposal
        .as_ref()
        .fixture("proposal")
        .authorization_digest
        .clone();
    crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

    super::handle_install_command(vec![
        package.display().to_string(),
        "--permanent".to_string(),
        "--operation".to_string(),
        proposed.operation.id.clone(),
        "--game".to_string(),
        game_root.display().to_string(),
    ])
    .fixture("install the authorized plan");

    let installed = crate::prelude::collect_files_recursive(&game_root.join("modloader")).unwrap_or_default();
    assert!(
        installed.iter().any(|file| file.file_name().is_some_and(|name| name == "demo_hd.txd")),
        "the authorized option is installed: {installed:?}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `an_authorized_deployment_installs_the_plan_it_authorized`, declared apart from the logic that reads them.
fn an_authorized_deployment_installs_the_plan_it_authorized_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("modloader/demo", "demo.txd"), ("Optional HD/modloader/demo", "demo_hd.txd")];
}

#[test]
fn a_permanent_install_installs_the_archive_a_package_carries()
{
    // Extraction unpacks an archive the package carries, but the plan
    // was built from the package's own listing: one opaque `Car.zip`. It
    // had nothing to copy, and the install failed with "install plan has
    // no operations" for a package that import handles.
    let CarrierFixture { root, game_root, package } = carrier_fixture("install-carrier");

    super::handle_install_command(vec![
        package.display().to_string(),
        "--permanent".to_string(),
        "--game".to_string(),
        game_root.display().to_string(),
    ])
    .fixture("install the carried mod");

    let installed = installed_names(&game_root);
    assert!(
        installed.iter().any(|name| name == "car.dff") && installed.iter().any(|name| name == "car.txd"),
        "the carried archive's files are installed: {installed:?}"
    );
    let scratch: Vec<_> = std::fs::read_dir(crate::prelude::state_directory(&game_root).join("tmp"))
        .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
        .unwrap_or_default();
    assert!(scratch.is_empty(), "the analysis scratch is removed: {scratch:?}");
    std::fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_new_mod_config_describes_the_archive_a_package_carries()
{
    // A config written straight from a package keeps no library source,
    // so a run extracts the package, unpacking the archive it carries.
    // Its roots came from the carrier's own listing (one opaque
    // `Car.zip`), so the mod deployed nothing.
    let CarrierFixture { root, game_root, package } = carrier_fixture("config-new-carrier");

    super::handle_config_new_command(vec![
        package.display().to_string(),
        "--game".to_string(),
        game_root.display().to_string(),
    ])
    .fixture("write the mod config");

    let config = crate::parsing::read_mod_config_json(
        &crate::prelude::state_directory(&game_root)
            .join("mods")
            .join(crate::prelude::package_id(&package))
            .join("mod.json"),
    )
    .fixture("read the mod config");
    let sources: Vec<&str> = config.install_roots.iter().map(|root| root.source.as_str()).collect();
    assert!(
        sources.iter().any(|source| source.to_ascii_lowercase().contains("modloader")),
        "the config installs the carried content: {sources:?}"
    );
    // The roots name folders of the tree a run extracts.
    let staged = crate::parsing::extract_archive_to_named_staging(&package, &game_root, &config.id)
        .fixture("extract as a run does");
    for source in &sources
    {
        assert!(staged.join(source).exists(), "{source} is in the extracted package");
    }
    std::fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_deploy_operation_authorizes_and_installs_the_archive_a_package_carries()
{
    // The proposal previewed the carrier's own listing, so the owner
    // was shown, and authorized, a plan that copies nothing.
    let CarrierFixture { root, game_root, package } = carrier_fixture("deploy-carrier");
    let proposed = crate::workspace::propose_deploy_operation(
        &game_root,
        &package,
        crate::workspace::OptionSelection::DeclaredOnly,
    )
    .fixture("propose");
    let preview = crate::workspace::preview_import_operation(
        &package,
        &game_root,
        crate::workspace::OptionSelection::DeclaredOnly,
        None,
    )
    .fixture("preview");
    assert!(
        // literal: allow: the fixture value is the specimen under judgment
        preview.operations.iter().any(|operation| operation.file_count == 2),
        "the proposal shows the carried files: {:?}",
        preview.operations.iter().map(|operation| &operation.source_root).collect::<Vec<_>>()
    );
    let digest = proposed
        .operation
        .proposal
        .as_ref()
        .fixture("proposal")
        .authorization_digest
        .clone();
    crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

    super::handle_install_command(vec![
        package.display().to_string(),
        "--permanent".to_string(),
        "--operation".to_string(),
        proposed.operation.id.clone(),
        "--game".to_string(),
        game_root.display().to_string(),
    ])
    .fixture("install the authorized plan");

    let installed = installed_names(&game_root);
    assert!(
        installed.iter().any(|name| name == "car.dff"),
        "the authorized carried files are installed: {installed:?}"
    );
    std::fs::remove_dir_all(&root).fixture("remove fixture");
}

/// A package archive that only carries another archive (`Car v1.zip`
/// holding `Car.zip`), the way many mods are downloaded.
fn write_carrier_package(root: &std::path::Path) -> std::path::PathBuf
{
    use std::io::Write;
    let zip_of = |entries: &[(&str, &[u8])]| -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in entries
        {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).fixture("zip entry");
            zip.write_all(bytes).fixture("zip bytes");
        }
        return zip.finish().fixture("finish zip").into_inner();
    };
    let inner = zip_of(&[
        ("modloader/Car/car.dff", b"model"),
        ("modloader/Car/car.txd", b"texture"),
    ]);
    let package = root.join("Car v1.zip");
    std::fs::write(&package, zip_of(&[("Car.zip", &inner)])).fixture("carrier package");
    return package;
}

struct CarrierFixture
{
    root: std::path::PathBuf,
    game_root: std::path::PathBuf,
    package: std::path::PathBuf,
}

fn carrier_fixture(name: &str) -> CarrierFixture
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game_root = root.join("game");
    std::fs::create_dir_all(&game_root).fixture("game");
    std::fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
    let package = write_carrier_package(&root);
    return CarrierFixture {
        root,
        game_root,
        package,
    };
}

fn installed_names(game_root: &std::path::Path) -> Vec<String>
{
    return crate::prelude::collect_files_recursive(&game_root.join("modloader"))
        .unwrap_or_default()
        .iter()
        .filter_map(|file| file.file_name().map(|name| name.to_string_lossy().to_string()))
        .collect();
}
