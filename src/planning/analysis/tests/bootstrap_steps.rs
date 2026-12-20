//! Tests for loader runtimes and proxies that install as bootstrap steps rather than loader content.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn the_modloader_asi_is_a_bootstrap_root_not_loader_content()
{
    let root = test_root("loader_asi_root");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("loader.zip");
    write_zip_package(
        &package,
        &[
            ("modloader.asi", "asi"),
            ("modloader/.data/config.txt", "data"),
        ],
    );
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
    let loader = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader.asi"))
        .expect("the loader ASI is planned");
    assert_eq!(
        loader.target_root, root,
        "an ASI loader must find the ModLoader ASI at the game root"
    );
    assert!(
        plan.operations.iter().all(|operation| {
            !operation.source_root.eq_ignore_ascii_case("modloader.asi")
                || !operation.target_root.starts_with(root.join("modloader"))
        }),
        "the loader itself is never installed inside its own loader folder"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_vulkan_runtime_beside_a_d3d9_proxy_is_a_bootstrap_step()
{
    // Fusion Fix ships vulkan.dll beside its d3d9.dll; the proxy loads it
    // from the game root. It was reported as an unplaceable manual file.
    let root = test_root("vulkan_runtime");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("proxy.zip");
    write_zip_package(
        &package,
        &[
            ("d3d9.dll", "proxy"),
            ("vulkan.dll", "runtime"),
            ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
        ],
    );

    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        report.manual_payloads.is_empty(),
        "the runtime is placed, not left as a manual step"
    );
    let options = crate::prelude::CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let vulkan = plan
        .operations
        .iter()
        .find(|operation| operation.source_root == "vulkan.dll")
        .fixture("the runtime has an install operation");
    assert_eq!(vulkan.target_kind, crate::prelude::TargetKind::BOOTSTRAP);
    assert_eq!(vulkan.target_root, root);
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn xlive_and_dxgi_proxies_are_bootstrap_steps()
{
    // A proxy the executable loads is the runtime layer, installed only as
    // a bootstrap step. XLiveLess replaces GTA IV's `xlive.dll`, and
    // ReShade for DirectX 10-12 games is `dxgi.dll`; neither was listed
    // (only `xliveless.dll` and ENB's `d3d11.dll` were), so a run copied
    // them as ordinary mod files and its cleanup took them away again.
    for (exe, proxy) in xlive_and_dxgi_proxies_are_bootstrap_steps_cases()
    {
        let root = test_root(&format!("proxy_{proxy}"));
        fs::write(root.join(exe), b"exe").fixture("write the game");
        let package = root.join("proxy.zip");
        write_zip_package(&package, &[(proxy, "proxy"), ("readme.txt", "notes")]);

        let report = analyze_package(&package, &root).fixture("analyze");
        let options = crate::prelude::CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case(proxy))
            .fixture("the proxy has an install operation");
        assert_eq!(operation.target_kind, crate::prelude::TargetKind::BOOTSTRAP, "{proxy}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
}

/// Cases for `xlive_and_dxgi_proxies_are_bootstrap_steps`, declared apart from the logic that reads them.
pub(super) fn xlive_and_dxgi_proxies_are_bootstrap_steps_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("GTAIV.exe", "xlive.dll"), ("GTA5.exe", "dxgi.dll")];
}
