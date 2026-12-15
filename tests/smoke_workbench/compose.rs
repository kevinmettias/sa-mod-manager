//! Composing a package from files picked across mods, with provenance.

use std::fs;
use super::*;

// Real-world shape: `INTER 'QuantV' 2023 ReShade Presets` (D:/GTA 5/Graphics)
// ships Presets/QuantV_basic.ini and QuantV_cinematic.ini differing mainly in
// the top-level Techniques line and per-effect [*.fx] settings.
/// The two source folders the compose fixture builds.
const SAMPLE_COMPOSE_SOURCES: [&str; 2] = ["alpha_src", "beta_src"];
/// The two compose mods: id, source folder and load order.
const SAMPLE_COMPOSE_MODS: [(&str, &str, i32); 2] =
    [("alpha", "alpha_src", 100), ("beta", "beta_src", 200)];

#[test]
fn compose_builds_a_package_from_picked_files_with_provenance()
{
    let root = temp_root("compose");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    for folder in SAMPLE_COMPOSE_SOURCES
    {
        fs::create_dir_all(root.join(folder).join("models").join("txd")).expect("create fixture");
    }
    fs::write(alpha.join("models").join("txd").join("skin.txd"), b"alpha-skin")
        .expect("write fixture");
    fs::write(beta.join("models").join("txd").join("skin.txd"), b"beta-skin")
        .expect("write fixture");
    fs::write(alpha.join("unique.txd"), b"unique").expect("write fixture");
    fs::write(alpha.join("vehicle.dff"), b"model").expect("write fixture");
    fs::write(beta.join("only_beta.txd"), b"beta-only").expect("write fixture");

    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, folder, load_order) in SAMPLE_COMPOSE_MODS
    {
        let source = root.join(folder);
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        config_paths.push((load_order, config_path));
    }
    let [(_, alpha_config), (_, beta_config)] = config_paths.as_slice() else
    {
        panic!("expected the alpha and beta configs, got {}", config_paths.len());
    };
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("stress.json"),
        format!(
            r#"{{"version":1,"name":"stress","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            alpha_config.display().to_string().replace('\\', "\\\\"),
            beta_config.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let root_text = root.to_str().expect("path");

    let winner_pack = root.join("winner_pack");
    run(
        &root,
        &[
            "compose",
            winner_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--save-plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(winner_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"beta-skin",
        "the profile winner is taken by default"
    );
    assert!(root.join("plan.json").is_file(), "the pick list is saved");

    // A saved plan replays the same selection.
    let replay_pack = root.join("replay_pack");
    run(
        &root,
        &[
            "compose",
            replay_pack.to_str().expect("path"),
            "--plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(replay_pack.join("models").join("txd").join("skin.txd"))
            .expect("read replayed file"),
        b"beta-skin",
    );
    let manifest =
        fs::read_to_string(root.join("winner_pack.compose.json")).expect("read manifest");
    assert!(manifest.contains("\"mod_id\": \"beta\""), "{manifest}");
    let readme = fs::read_to_string(winner_pack.join("README.txt")).expect("read provenance");
    assert!(readme.contains("Composition provenance"), "{readme}");
    assert!(readme.contains("models/txd/skin.txd <- beta"), "{readme}");

    let from_pack = root.join("from_pack");
    run(
        &root,
        &[
            "compose",
            from_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--from",
            "alpha",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(from_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"alpha-skin",
        "--from takes the named mod's copy"
    );

    // A --from pick the named mod does not provide says so, rather than
    // implying the mod was expected to carry it.
    let missing_pack = root.join("missing_pack");
    let missing = run(
        &root,
        &[
            "compose",
            missing_pack.to_str().expect("path"),
            "--take",
            "only_beta.txd",
            "--from",
            "alpha",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    let missing_text = String::from_utf8_lossy(&missing.stdout);
    assert!(
        missing_text.contains("only_beta.txd (not provided by alpha)"),
        "an --from miss says why: {missing_text}"
    );

    // A skip pattern curates the pick: family textures minus one target.
    let skip_pack = root.join("skip_pack");
    run(
        &root,
        &[
            "compose",
            skip_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--skip",
            "models/txd/skin.txd",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(
        skip_pack.join("unique.txd").is_file(),
        "unskipped texture is copied"
    );
    assert!(
        !skip_pack.join("models").join("txd").join("skin.txd").exists(),
        "a skipped target is left out of the package"
    );

    let picked = root.join("picked_pack");
    let picked_output = run(
        &root,
        &[
            "compose",
            picked.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--import",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&picked_output.stdout)
        .contains("imported composed package: picked_pack"));
    let listed = run(&root, &["mod", "list", "--json", "--game", root_text]);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("picked_pack"));
    let profile = fs::read_to_string(root.join(".sa-mod-manager").join("profiles").join("stress.json"))
        .expect("read profile");
    assert!(profile.contains("picked_pack"), "{profile}");

    let assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--family",
            "texture",
            "--json",
            "--game",
            root_text,
        ],
    );
    let assets = String::from_utf8_lossy(&assets.stdout);
    assert!(assets.contains("models/txd/skin.txd"), "{assets}");
    assert!(assets.contains("unique.txd"), "{assets}");
    assert!(
        !assets.contains("vehicle.dff"),
        "family filter lists only that family: {assets}"
    );

    let beta_assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--from",
            "beta",
            "--json",
            "--game",
            root_text,
        ],
    );
    let beta_assets = String::from_utf8_lossy(&beta_assets.stdout);
    assert!(
        beta_assets.contains("models/txd/skin.txd"),
        "{beta_assets}"
    );
    assert!(
        !beta_assets.contains("unique.txd"),
        "the mod filter lists only that mod's targets: {beta_assets}"
    );

    let texture_pack = root.join("texture_pack");
    run(
        &root,
        &[
            "compose",
            texture_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(texture_pack
        .join("models")
        .join("txd")
        .join("skin.txd")
        .is_file());
    assert!(texture_pack.join("unique.txd").is_file());
    assert!(
        !texture_pack.join("vehicle.dff").exists(),
        "an asset family pick takes only that family"
    );

    let empty_pack = root.join("empty_pack");
    let output = run(
        &root,
        &[
            "compose",
            empty_pack.to_str().expect("path"),
            "--take",
            "nothing/*.xyz",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("unmatched: nothing/*.xyz"));
    fs::remove_dir_all(&root).expect("remove fixture");
}
