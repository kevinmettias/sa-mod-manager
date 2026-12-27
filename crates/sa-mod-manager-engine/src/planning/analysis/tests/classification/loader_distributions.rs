//! Tests for packages that ship a loader runtime itself, alone or bundled with a mod.

use super::*;

#[test]
fn the_loaders_own_ini_beside_its_runtime_keeps_the_distribution_global()
{
    // ModLoader's config sits loose in `modloader/` beside `.data`. A
    // package carrying it is still the loader's own tree: sandboxing it
    // moved `.data/plugins` into `modloader/100_<pkg>/`, where the loader
    // never looks, so no ModLoader mod would load at all.
    let root = test_root("loader_dist_with_ini");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("modloader_0.3.9.zip");
    write_zip_package(
        &package,
        &[
            ("modloader.asi", "asi"),
            ("modloader/modloader.ini", "[Config]"),
            ("modloader/.data/plugins/std.asi.dll", "plugin"),
            ("modloader/.data/plugins/gta3/std.data.dll", "plugin"),
            ("modloader/.profiles", ""),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let sandboxed: Vec<&str> = report
        .install_candidates
        .iter()
        .map(|candidate| candidate.source_root.as_str())
        .filter(|source| source.to_ascii_lowercase().starts_with("modloader/"))
        .collect();
    assert!(sandboxed.is_empty(), "the loader's own files are not a mod: {sandboxed:?}");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let tree = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader"))
        .expect("one runtime tree");
    assert_eq!(
        tree.target_root,
        root.join("modloader"),
        "the plugins land in modloader/.data, where the loader reads them"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_pack_bundling_the_loader_with_a_mod_still_sandboxes_the_mod()
{
    let root = test_root("loader_bundle_with_mod");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("bundle.zip");
    write_zip_package(
        &package,
        &[
            ("modloader.asi", "asi"),
            ("modloader/.data/plugins/std.asi.dll", "plugin"),
            ("modloader/Better Cars/infernus.dff", "model"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .install_candidates
            .iter()
            .all(|candidate| candidate.target_strategy != "loader root"),
        "a mod folder means this is not a bare loader distribution"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_cleo_distribution_keeps_its_own_plugin_layout()
{
    // CLEO 4 itself ships its plugins as `cleo/IniFiles.cleo`, but every
    // `.cleo` was sent to CLEO/cleo_plugins, CLEO 5's folder: installed on
    // a game without CLEO, CLEO 4 then never loaded its own plugins. And on
    // a CLEO 4 game the rule for that game moved CLEO 5's own plugins out
    // of cleo_plugins, though the package replaces that CLEO with CLEO 5.
    let cases = [
        (
            "cleo4_on_none",
            Vec::new(),
            vec![("CLEO.asi", "cleo4"), ("cleo/IniFiles.cleo", "p"), ("cleo/IntOperations.cleo", "p")],
            ("cleo/IniFiles.cleo", vec!["CLEO", "IniFiles.cleo"]),
        ),
        (
            "cleo5_on_cleo4",
            vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"],
            vec![("cleo.asi", "cleo5"), ("cleo/cleo_plugins/SA.IniFiles.cleo", "p"), ("cleo/.cleo_config.ini", "c")],
            ("cleo/cleo_plugins/SA.IniFiles.cleo", vec!["CLEO", "cleo_plugins", "SA.IniFiles.cleo"]),
        ),
    ];
    for (name, installed, package_files, (plugin, expected)) in cases
    {
        let root = test_root(&format!("cleo_distribution_{name}"));
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        for file in installed
        {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                .expect("the test fixture is created before this assertion reads it");
            fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
        }
        let package = root.join("cleo.zip");
        write_zip_package(&package, &package_files);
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
        let landed: Vec<PathBuf> = plan
            .operations
            .iter()
            .filter_map(|operation| {
                let source = operation.source_root.trim_end_matches('/');
                let relative = if plugin == source
                {
                    plugin.rsplit('/').next()
                }
                else
                {
                    plugin.strip_prefix(&format!("{source}/"))
                };
                return relative.map(|relative| operation.target_root.join(relative));
            })
            .collect();
        let expected_path = expected.iter().fold(root.clone(), |path, part| path.join(part));

        assert_eq!(landed, vec![expected_path], "{name}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
}
