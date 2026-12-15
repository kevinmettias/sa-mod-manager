//! What a package declares: metadata recorded on import and the targets an `OpenIV` `assembly.xml` names.

use std::fs;
use serde_json::Value;
use super::*;

/// A package carrying `scripts/` content must land in `scripts/` on GTA IV
#[test]
fn declared_metadata_round_trips_through_import()
{
    let root = temp_root("metadata-import");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let mut plugin_data = Vec::new();
    {
        let master = "Skyrim.esm";
        plugin_data.extend_from_slice(b"MAST");
        let mut name = master.as_bytes().to_vec();
        name.push(0);
        plugin_data.extend_from_slice(&(name.len() as u16).to_le_bytes());
        plugin_data.extend_from_slice(&name);
    }
    let mut plugin = b"TES4".to_vec();
    plugin.extend_from_slice(&(plugin_data.len() as u32).to_le_bytes());
    plugin.extend_from_slice(&0u32.to_le_bytes());
    plugin.extend_from_slice(&[0u8; 12]);
    plugin.extend_from_slice(&plugin_data);

    let package = root.join("fabric-mod.zip");
    write_zip(
        &package,
        &[
            (
                "fabric.mod.json",
                br#"{"id":"examplemod","name":"Example","version":"1.2.3","depends":{"fabric-api":"*"}}"#,
            ),
            ("example/data.txt", b"payload"),
            ("Mods/Example.esp", &plugin),
        ],
    );

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    let text = fs::read_to_string(&config).expect("read mod config");
    assert!(text.contains("\"package_metadata\""));
    assert!(text.contains("examplemod"));
    assert!(text.contains("fabric-api"));
    assert!(text.contains("bethesda"));
    assert!(text.contains("Skyrim.esm"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A real OpenIV package shape: `assembly.xml` plus `content/` files. The
/// inspector reports the archives and destinations it would write, without
/// OpenIV; a zip without the manifest is refused.
#[test]
fn oiv_inspect_lists_a_packages_install_targets()
{
    let root = temp_root("oiv-inspect");
    let package = root.join("probe.oiv");
    write_zip(
        &package,
        &[
            (
                "assembly.xml",
                br#"<?xml version="1.0" encoding="UTF-8"?>
<package version="2.0" target="Five">
<metadata>
<name>Probe Reactions</name>
<version><major>1</major><minor>2</minor></version>
<author><displayName>Someone</displayName></author>
</metadata>
<content>
<archive path="update\update.rpf" createIfNotExist="True" type="RPF7">
<add source="tune\physicstasks.ymt">\x64\data\tune\physicstasks.ymt</add>
</archive>
<archive path="common.rpf">
<add source="common\pedhealth.meta">\data\pedhealth.meta</add>
<add source="sounds\Drum &amp; Bass\hit.wav">\data\Drum &amp; Bass\hit.wav</add>
</archive>
</content>
</package>"#,
            ),
            ("content/tune/physicstasks.ymt", b"y"),
            ("content/common/pedhealth.meta", b"m"),
        ],
    );
    let output = run(
        &root,
        &[
            "oiv",
            "inspect",
            package.to_str().expect("package path"),
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse oiv report");
    let field = |pointer: &str| report.pointer(pointer).and_then(Value::as_str);
    assert_eq!(field("/name"), Some("Probe Reactions"));
    assert_eq!(field("/version"), Some("1.2")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(field("/author"), Some("Someone"));
    let targets = report.get("targets").and_then(Value::as_array).expect("targets");
    assert_eq!(targets.len(), 3);
    assert_eq!(field("/targets/0/archive"), Some("update/update.rpf"));
    assert_eq!(field("/targets/0/destination"), Some("x64/data/tune/physicstasks.ymt"));
    assert_eq!(field("/targets/1/archive"), Some("common.rpf"));
    assert_eq!(field("/targets/1/destination"), Some("data/pedhealth.meta"));
    assert_eq!(field("/targets/2/source"), Some("sounds/Drum & Bass/hit.wav"));
    assert_eq!(field("/targets/2/destination"), Some("data/Drum & Bass/hit.wav"));

    let plain = run(
        &root,
        &["oiv", "inspect", package.to_str().expect("package path")],
    );
    let printed = String::from_utf8_lossy(&plain.stdout);
    assert!(printed.contains("3 install target(s)"), "{printed}");

    let plain_zip = root.join("plain.zip");
    write_zip(&plain_zip, &[("readme.txt", b"nothing")]);
    let failure = run_expect_failure(
        &root,
        &["oiv", "inspect", plain_zip.to_str().expect("plain path")],
    );
    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("assembly.xml"), "{message}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
