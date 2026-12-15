//! Mod Loader trees: the loader's own runtime distribution versus a bundle, and the loader folder named as a destination.

use std::fs;
use super::*;

/// The Mod Loader distribution is the loader's own runtime: its `modloader`
/// tree installs into the game's loader folder as a bootstrap layer. A mod
/// pack that bundles the loader beside its own `modloader/<mod>` content still
/// sandboxes that content, because only a pure runtime tree is global.
#[test]
fn a_loader_distribution_is_runtime_but_a_bundle_stays_mod_content()
{
    let root = temp_root("loader-distribution");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let loader = root.join("loader.zip");
    write_zip(
        &loader,
        &[
            ("modloader.asi", b"loader"),
            ("modloader/.data/plugins/gta3/std.data.dll", b"plugin"),
            (
                "Readme.txt",
                b"Extract *modloader.asi* and *modloader* folder into your game directory.",
            ),
        ],
    );
    run(&root, &["import", &loader.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "loader", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse loader");
    let tree = info
        .pointer("/roots")
        .and_then(serde_json::Value::as_array)
        .expect("roots")
        .iter()
        .find(|listed| listed["source"] == "modloader")
        .expect("loader tree root");
    assert_eq!(tree["kind"], "bootstrap");
    assert_eq!(tree["target"], "modloader");

    let bundle = root.join("bundle.zip");
    write_zip(
        &bundle,
        &[
            ("modloader.asi", b"loader"),
            ("modloader/.data/plugins/gta3/std.data.dll", b"plugin"),
            ("modloader/_ESSENTIALS/SilentPatch/SilentPatch.asi", b"asi"),
        ],
    );
    run(&root, &["import", &bundle.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "bundle", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse bundle");
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
    let tree = roots
        .iter()
        .find(|listed| listed["source"] == "modloader/.data")
        .expect("bundle loader data root");
    assert_eq!(tree["kind"], "modloader");
    assert!(tree["target"]
        .as_str()
        .expect("target")
        .starts_with("modloader/100_"));
    assert!(
        !roots.iter().any(|listed| listed["target"] == "modloader"),
        "a bundle's loader tree is not the runtime distribution"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// "Put \"REAL WEAPON SOUNDS\" to your \"modloader\" folder" names the loader
/// as the destination, not as a second source, and the loader-wrapper prefix
/// must not make the source look like a loader container to collapse. The
/// plan keeps `modloader/REAL WEAPON SOUNDS` whole inside the package sandbox.
#[test]
fn a_quoted_destination_after_your_is_not_a_source()
{
    let root = temp_root("quoted-destination");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("weapon-sounds.zip");
    write_zip(
        &package,
        &[
            (
                "modloader/REAL WEAPON SOUNDS/GENRL/Bank_046/sound_001.wav",
                b"wav",
            ),
            (
                "README Installation.txt",
                b"Installation:\n1). Put \"REAL WEAPON SOUNDS\" to your \"modloader\" folder.\n",
            ),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);
    let info = run(&root, &["mod", "info", "weapon-sounds", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
    assert_eq!(roots.len(), 1, "{roots:?}");
    assert_eq!(info.pointer("/roots/0/source"), Some(&serde_json::json!("modloader/REAL WEAPON SOUNDS")));
    assert!(info
        .pointer("/roots/0/target")
        .and_then(serde_json::Value::as_str)
        .expect("target")
        .starts_with("modloader/100_"));
    fs::remove_dir_all(&root).expect("remove fixture");
}
