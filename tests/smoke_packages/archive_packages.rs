//! Packages carrying archives: nested archive flattening and DriveV-style manual archive steps.

use std::fs;
use super::*;

/// A package carrying an archive inside it is opaque to the archive listing;
/// extraction flattens the inner payload, and the import must plan from the
/// deployed source rather than record the carrier as a manual step.
#[test]
fn a_nested_archive_package_imports_its_flattened_content()
{
    use std::io::Write;
    let root = temp_root("nested-import");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);

    let inner = root.join("inner.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&inner).expect("create inner"));
    zip.start_file(
        "CLEO/nested.cs",
        zip::write::SimpleFileOptions::default(),
    )
    .expect("start inner");
    zip.write_all(b"script").expect("write inner");
    zip.finish().expect("finish inner");

    let outer = root.join("outer.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&outer).expect("create outer"));
    zip.start_file(
        "Pack/inner.zip",
        zip::write::SimpleFileOptions::default(),
    )
    .expect("start outer");
    zip.write_all(&fs::read(&inner).expect("read inner"))
        .expect("write outer");
    zip.finish().expect("finish outer");

    run(
        &root,
        &["import", outer.to_str().expect("outer path"), "--game", &game],
    );
    let listed = run(&root, &["mod", "list", "--json", "--game", &game]);
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).expect("parse mods");
    let id = listed.pointer("/0/id").and_then(serde_json::Value::as_str).expect("mod id");
    let config: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            root.join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json"),
        )
        .expect("read config"),
    )
    .expect("parse config");
    let roots = config.pointer("/install_roots").and_then(serde_json::Value::as_array).expect("roots");
    assert_eq!(roots.len(), 1, "the flattened CLEO folder is a root: {config}");
    assert_eq!(config.pointer("/install_roots/0/source"), Some(&serde_json::json!("Pack/CLEO")));
    assert_eq!(config.pointer("/install_roots/0/target"), Some(&serde_json::json!("CLEO")));
    assert!(
        config.pointer("/manual_payloads").and_then(serde_json::Value::as_array).expect("steps").is_empty(),
        "the carrier is no longer a manual step: {config}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The DriveV-shaped package (stress batch 23's optional block) imports as
/// manual steps: an Install/Uninstall `.oiv` pair, a readme-declared archive
/// destination for the traffic data, its originals under `Uninstall/`, and a
/// FiveM resource that no rule recognises.
#[test]
fn drivev_style_package_imports_as_manual_archive_steps()
{
    let root = temp_root("drivev-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("drivev.zip");
    write_zip(
        &package,
        &[
            ("Install.oiv", b"PK"),
            ("Uninstall.oiv", b"PK"),
            ("FiveM/vehicles.meta", b"<xml/>"),
            ("FiveM/__resource.lua", b"resource"),
            ("Optional Traffic Edits/popcycle.dat", b"traffic"),
            (
                "Optional Traffic Edits/Uninstall/popcycle.dat",
                b"original",
            ),
            (
                "Installation readme.txt",
                b"Optional Traffic Edits installation path : Mods/Update/update.rpf/common/data/\n",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "drivev", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots").len(), 0);
    let payloads = info
        .pointer("/manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("manual payloads");
    let payload = |suffix: &str| {
        payloads
            .iter()
            .find(|payload| {
                payload["path"]
                    .as_str()
                    .map(|path| path.ends_with(suffix))
                    .unwrap_or(false)
            })
            .expect("payload listed")
    };
    assert_eq!(
        payloads.len(),
        3,
        "only the base pair and the unrecognised FiveM tree apply before the option is chosen"
    );
    assert_eq!(payload("Install.oiv")["tool"], "OpenIV");
    assert_eq!(payload("Uninstall.oiv")["tool"], "uninstall");
    assert_eq!(payload("FiveM")["tool"], "manual placement");
    let options: Vec<&str> = info
        .pointer("/available_options")
        .and_then(serde_json::Value::as_array)
        .expect("options")
        .iter()
        .filter_map(|option| option.as_str())
        .collect();
    assert!(options.contains(&"Optional Traffic Edits"));
    run(
        &root,
        &["option", "drivev", "Optional Traffic Edits", "on", "--game", &game],
    );
    let info = run(&root, &["mod", "info", "drivev", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let payloads = info.pointer("/manual_payloads").and_then(serde_json::Value::as_array).expect("manual payloads");
    assert_eq!(payloads.len(), 5, "the traffic edit adds its install/restore pair");
    let payload = |suffix: &str| {
        payloads
            .iter()
            .find(|payload| {
                payload["path"]
                    .as_str()
                    .map(|path| path.ends_with(suffix))
                    .unwrap_or(false)
            })
            .expect("payload listed")
    };
    assert_eq!(
        payload("Optional Traffic Edits/popcycle.dat")["tool"],
        "OpenIV",
        "the readme destination makes the traffic file an archive step"
    );
    let evidence = payload("Optional Traffic Edits/popcycle.dat")["readme_evidence"]
        .as_str()
        .expect("readme evidence");
    assert!(evidence.contains("Installation readme.txt line 1"), "{evidence}");
    assert!(evidence.contains("Mods/Update/update.rpf/common/data/"), "{evidence}");
    assert_eq!(
        payload("Optional Traffic Edits/Uninstall/popcycle.dat")["tool"],
        "uninstall",
        "the originals under Uninstall/ are removal steps"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
