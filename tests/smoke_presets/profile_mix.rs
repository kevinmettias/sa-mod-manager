//! Profile-level preset mix recording the chosen overlay values as patches.

use std::fs;
use serde_json::Value;
use super::*;

/// The three preset mods: id, source folder and load order.
const SAMPLE_PRESET_MODS: [(&str, &str, i32); 3] = [
    ("alpha", "alpha_src", 100),
    ("beta", "beta_src", 200),
    ("gamma", "gamma_src", 50),
];

#[test]
fn preset_mix_profile_records_chosen_overlay_values_as_patches()
{
    let root = temp_root("preset-mix-profile");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    let gamma = root.join("gamma_src");
    fs::create_dir_all(&alpha).expect("create fixture");
    fs::create_dir_all(&beta).expect("create fixture");
    fs::create_dir_all(&gamma).expect("create fixture");
    fs::write(alpha.join("ReShade.ini"), "[GENERAL]\nKey=alpha\nShared=1\n")
        .expect("write fixture");
    fs::write(beta.join("ReShade.ini"), "[GENERAL]\nKey=beta\nShared=1\n")
        .expect("write fixture");
    fs::write(
        gamma.join("ReShade.ini"),
        "[GENERAL]\nKey=gamma\nThird=3\n",
    )
    .expect("write fixture");
    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, folder, load_order) in SAMPLE_PRESET_MODS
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
    let [(_, alpha_config), (_, beta_config), (_, gamma_config)] = config_paths.as_slice() else
    {
        panic!("expected three preset mod configs, got {config_paths:?}");
    };
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}},{{"id":"gamma","enabled":true,"load_order":50,"config":"{}"}}]}}"#,
            alpha_config.display().to_string().replace('\\', "\\\\"),
            beta_config.display().to_string().replace('\\', "\\\\"),
            gamma_config.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let root_text = root.to_str().expect("path");

    let diff = run(
        &root,
        &[
            "preset",
            "diff-profile",
            "--target",
            "ReShade.ini",
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let diff = String::from_utf8_lossy(&diff.stdout);
    assert!(diff.contains("[GENERAL] Key"), "{diff}");
    assert!(diff.contains("base=beta"), "{diff}");
    assert!(diff.contains("overlay=alpha"), "{diff}");

    // Without --from the nearest losing provider is the overlay, like
    // diff-profile's default.
    let default_loser = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
            "--json",
        ],
    );
    let default_loser: serde_json::Value =
        serde_json::from_slice(&default_loser.stdout).expect("parse default-loser mix");
    assert_eq!(default_loser.get("overlay_mod").and_then(Value::as_str), Some("alpha"));
    assert_eq!(default_loser.get("operations").and_then(Value::as_u64), Some(1));
    assert_eq!(default_loser.get("applied").and_then(Value::as_bool), Some(false));

    let output = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--from",
            "alpha",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("operations: 1"));
    let patches = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let patches = String::from_utf8_lossy(&patches.stdout);
    assert!(patches.contains("ReShade.ini"), "{patches}");
    assert!(patches.contains("set-key"), "{patches}");
    assert!(patches.contains("alpha"), "{patches}");

    // A dry run reports the same operation without writing a second patch.
    run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--from",
            "alpha",
            "--only",
            "GENERAL/Key",
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
        ],
    );
    let again = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let again = String::from_utf8_lossy(&again.stdout);
    assert_eq!(
        again.matches("set-key").count(),
        1,
        "dry run wrote no extra patch: {again}"
    );

    // An ordered recipe takes values from more than one losing provider: the
    // first pick's key, then the second pick's value for the same key, exactly
    // like `preset mix-plan` applied to a file.
    let recipe = root.join("mix-plan.json");
    fs::write(
        &recipe,
        r#"{"version":1,"picks":[{"from":"alpha","only":["GENERAL/Key"]},{"from":"gamma"}]}"#,
    )
    .expect("write plan");
    let planned = run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--plan",
            recipe.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
            "--json",
        ],
    );
    let planned: serde_json::Value =
        serde_json::from_slice(&planned.stdout).expect("parse preset mix plan");
    assert_eq!(planned.get("picks").and_then(Value::as_array).map(Vec::len), Some(2));
    assert_eq!(planned.pointer("/picks/0/overlay_mod").and_then(Value::as_str), Some("alpha"));
    assert_eq!(planned.pointer("/picks/1/overlay_mod").and_then(Value::as_str), Some("gamma"));
    // The mix above already patched alpha's Key into the deployed file, so
    // the first pick changes nothing a run writes; only gamma's Key does.
    assert_eq!(planned.pointer("/picks/0/operations").and_then(Value::as_u64), Some(0));
    assert_eq!(planned.pointer("/picks/1/operations").and_then(Value::as_u64), Some(1));
    assert_eq!(planned.get("operations").and_then(Value::as_u64), Some(1));
    assert_eq!(planned.get("applied").and_then(Value::as_bool), Some(false));
    run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--plan",
            recipe.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let after_plan = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let after_plan = String::from_utf8_lossy(&after_plan.stdout);
    assert_eq!(after_plan.matches("set-key").count(), 2, "{after_plan}");

    let saved = root.join("saved-mix-plan.json");
    run(
        &root,
        &[
            "preset",
            "mix-profile",
            "--target",
            "ReShade.ini",
            "--from",
            "alpha",
            "--only",
            "GENERAL/Key",
            "--save-plan",
            saved.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
            "--dry-run",
        ],
    );
    let saved_text = fs::read_to_string(&saved).expect("read saved plan");
    assert!(saved_text.contains("\"from\": \"alpha\""), "{saved_text}");
    assert!(saved_text.contains("GENERAL/Key"), "{saved_text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
