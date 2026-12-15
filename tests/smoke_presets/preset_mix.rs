//! Preset mix and mix-plan on single config files, including legacy code-page bases.

use std::fs;
use serde_json::Value;
use super::*;

#[test]
fn preset_inspect_and_mix_work_on_reshade_style_configs()
{
    let root = temp_root("preset-mix");
    let base = root.join("ReShade.ini");
    fs::write(
        &base,
        "; base preset\n[GENERAL]\nEffectSearchPaths=.\nPreprocessorDefinitions=RESHADE_\n",
    )
    .expect("write fixture");
    let overlay = root.join("Preset.ini");
    fs::write(
        &overlay,
        "[GENERAL]\nPreprocessorDefinitions=MY_DEF\n[Effects]\nTechnique=Levels\n",
    )
    .expect("write fixture");
    let output = run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--output",
            "mixed.ini",
            "--only",
            "GENERAL/PreprocessorDefinitions",
            "--save-plan",
            "saved-plan.json",
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("applied: 1"));
    let mixed = fs::read_to_string(root.join("mixed.ini")).expect("read mixed preset");
    assert!(mixed.contains("PreprocessorDefinitions=MY_DEF"), "{mixed}");
    assert!(!mixed.contains("Technique=Levels"), "only the selection applies");
    assert!(mixed.contains("; base preset"), "layout is preserved");

    // The saved recipe replays the same mix through mix-plan.
    let saved = fs::read_to_string(root.join("saved-plan.json")).expect("read saved plan");
    let plan: serde_json::Value = serde_json::from_str(&saved).expect("parse saved plan");
    assert_eq!(plan.get("version").and_then(Value::as_u64), Some(1));
    assert_eq!(
        plan.pointer("/picks/0/only/0").and_then(Value::as_str),
        Some("GENERAL/PreprocessorDefinitions")
    );
    run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("path"),
            "--plan",
            "saved-plan.json",
            "--output",
            "replayed.ini",
        ],
    );
    let replayed = fs::read_to_string(root.join("replayed.ini")).expect("read replayed preset");
    assert_eq!(replayed, mixed, "a saved plan replays the same mix");

    // A section wildcard takes every setting the overlay has in that section.
    run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--output",
            "section.ini",
            "--only",
            "GENERAL/*",
        ],
    );
    let section = fs::read_to_string(root.join("section.ini")).expect("read section mix");
    assert!(section.contains("PreprocessorDefinitions=MY_DEF"), "{section}");
    assert!(!section.contains("Technique=Levels"), "other sections stay out");

    let listed = run(&root, &["preset", "inspect", "mixed.ini"]);
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(
        listed.contains("[GENERAL] PreprocessorDefinitions = MY_DEF"),
        "{listed}"
    );

    // The same mix can be exported as a portable profile patch document and
    // imported into a profile, so a mix needs no materialized file.
    let exported = run(
        &root,
        &[
            "preset",
            "export-patches",
            base.to_str().expect("path"),
            overlay.to_str().expect("path"),
            "--target",
            "ReShade.ini",
            "--output",
            "mix-patches.json",
            "--only",
            "GENERAL/PreprocessorDefinitions",
        ],
    );
    assert!(String::from_utf8_lossy(&exported.stdout).contains("operations: 1"));
    let root_text = root.to_str().expect("path");
    run(&root, &["profile-new", "p", root_text]);
    run(
        &root,
        &[
            "profile-import-patches",
            "p",
            "mix-patches.json",
            "--game",
            root_text,
        ],
    );
    let patches = run(&root, &["profile-patches", "p", "--json", "--game", root_text]);
    let patches = String::from_utf8_lossy(&patches.stdout);
    assert!(patches.contains("ReShade.ini"), "{patches}");
    assert!(patches.contains("PreprocessorDefinitions"), "{patches}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_plan_takes_settings_from_several_presets()
{
    let root = temp_root("preset-mix-plan");
    let base = root.join("Base.ini");
    fs::write(&base, "; base\n[GENERAL]\nSharp=1\nSky=0\nCloud=0\n").expect("write base");
    let cinematic = root.join("Cinematic.ini");
    fs::write(&cinematic, "[GENERAL]\nSharp=5\nSky=2\nCloud=6\n").expect("write overlay");
    let bright = root.join("Bright.ini");
    fs::write(&bright, "[GENERAL]\nSky=9\nCloud=8\n").expect("write overlay");
    let plan = root.join("plan.json");
    fs::write(
        &plan,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "picks": [
                {"from": cinematic.display().to_string(), "only": ["GENERAL/Sharp"]},
                {"from": bright.display().to_string(), "only": ["GENERAL/Sky"]},
            ]
        }))
        .expect("serialize plan"),
    )
    .expect("write plan");
    let output = run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("base path"),
            "--plan",
            plan.to_str().expect("plan path"),
            "--output",
            "mixed.ini",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse mix plan report");
    assert_eq!(report.get("applied").and_then(Value::as_u64), Some(2));
    assert_eq!(report.pointer("/picks/0/applied").and_then(Value::as_u64), Some(1));
    assert_eq!(report.pointer("/picks/1/applied").and_then(Value::as_u64), Some(1));
    let mixed = fs::read_to_string(root.join("mixed.ini")).expect("read mixed preset");
    assert!(mixed.contains("Sharp=5"), "{mixed}");
    assert!(mixed.contains("Sky=9"), "{mixed}");
    assert!(mixed.contains("Cloud=0"), "unselected settings keep the base value");

    let dry = run(
        &root,
        &[
            "preset",
            "mix-plan",
            base.to_str().expect("base path"),
            "--plan",
            plan.to_str().expect("plan path"),
            "--output",
            "dry.ini",
            "--dry-run",
        ],
    );
    assert!(String::from_utf8_lossy(&dry.stdout).contains("dry run"));
    assert!(!root.join("dry.ini").exists(), "a dry run writes nothing");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_preserves_a_legacy_code_page_base()
{
    // ENB/ReShade presets are often saved in Windows-1252. Reading them as
    // UTF-8 failed outright; mixing must both accept them and write the output
    // back in the same code page rather than silently turning it into UTF-8.
    let root = temp_root("preset-cp1252");
    let base = root.join("enbseries.ini");
    let mut base_bytes = b"[GENERAL]\r\nName=Animac".to_vec();
    base_bytes.push(0xE7);
    base_bytes.push(0xE3);
    base_bytes.extend_from_slice(b"o\r\nKey=1\r\n");
    fs::write(&base, &base_bytes).expect("write base fixture");
    let overlay = root.join("overlay.ini");
    fs::write(&overlay, "[GENERAL]\nKey=2\n").expect("write overlay fixture");

    let difference = run(
        &root,
        &[
            "preset",
            "diff",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
        ],
    );
    assert!(
        String::from_utf8_lossy(&difference.stdout).contains("Key"),
        "a legacy code page diagnosis still diffs: {}",
        String::from_utf8_lossy(&difference.stdout)
    );

    let output = run(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
            "--output",
            "mixed.ini",
            "--only",
            "GENERAL/Key",
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("applied: 1"));
    let mixed = fs::read(root.join("mixed.ini")).expect("read mixed bytes");
    assert!(
        mixed
            .windows(2)
            .any(|pair| pair == [0xE7, 0xE3]),
        "the cp1252 bytes survive the mix: {mixed:02X?}"
    );
    assert!(
        String::from_utf8_lossy(&mixed).contains("Key=2"),
        "the selected setting is applied"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn preset_mix_refuses_a_value_the_base_code_page_cannot_hold()
{
    // A cp1252 base cannot represent a Greek omega; writing it as `?` would
    // silently corrupt the value the user asked to take from the overlay.
    let root = temp_root("preset-cp1252-unrepresentable");
    let base = root.join("enbseries.ini");
    let mut base_bytes = b"[GENERAL]\r\nKey=1\r\n".to_vec();
    base_bytes.push(0xE7);
    base_bytes.extend_from_slice(b"\r\n");
    fs::write(&base, &base_bytes).expect("write base fixture");
    let overlay = root.join("overlay.ini");
    fs::write(&overlay, "[GENERAL]\nKey=Ω\n").expect("write overlay fixture");

    let failure = run_expect_failure(
        &root,
        &[
            "preset",
            "mix",
            base.to_str().expect("base path"),
            overlay.to_str().expect("overlay path"),
            "--output",
            "out.ini",
            "--only",
            "GENERAL/Key",
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failure.stdout),
        String::from_utf8_lossy(&failure.stderr)
    );
    assert!(message.contains("Windows-1252"), "{message}");
    assert!(message.contains("U+03A9"), "{message}");
    assert!(
        !root.join("out.ini").exists(),
        "a refused mix writes nothing"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
