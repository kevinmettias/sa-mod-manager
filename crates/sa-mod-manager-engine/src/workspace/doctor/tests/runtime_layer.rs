//! Tests for runtime-layer findings and the imported mods that provide bootstrap files.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SAMPLE_LOAD_ORDER: i32 = 100;

#[test]
fn a_runtime_loader_hint_names_bootstrap_install_not_prepare_run()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-hint-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).expect("create fixture");
    fs::write(
        state.join("profiles").join("default.json"),
        r#"{"version":1,"name":"default","mods":[{"id":"scripthookv","enabled":true,"load_order":100,"config":"x"}]}"#,
    )
    .expect("write fixture");

    let hint = provider_hint(
        &root,
        &[("scripthookv".to_string(), "dinput8.dll".to_string())],
    );
    assert!(hint.contains("bootstrap-install scripthookv"), "{hint}");
    assert!(!hint.contains("prepare-run"), "{hint}");

    let hint = provider_hint(
        &root,
        &[("scripthookv".to_string(), "ScriptHookV.dll".to_string())],
    );
    assert!(hint.contains("is on in this profile"), "{hint}");
    assert!(!hint.contains("turn that mod on"), "{hint}");
    assert!(!hint.contains("bootstrap-install"), "{hint}");

    let hint = provider_hint(
        &root,
        &[("other_mod".to_string(), "ScriptHookV.dll".to_string())],
    );
    assert!(hint.contains("turn that mod on in the profile"), "{hint}");
    remove_fixture(&root);
}

#[test]
fn library_bootstrap_providers_name_the_imported_mod()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-providers-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let source = root.join("library").join("shv").join("source");
    fs::create_dir_all(&source).expect("create fixture");
    fs::write(source.join("ScriptHookV.dll"), b"dll").expect("write fixture");
    let dir = state_directory(&root).join("mods").join("shv");
    fs::create_dir_all(&dir).expect("create fixture");
    fs::write(
        dir.join("mod.json"),
        format!(
            r#"{{"version":1,"id":"shv","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let providers = super::super::library_bootstrap_providers(&root, &["ScriptHookV.dll"]);
    assert_eq!(providers, vec![("shv".to_string(), "scripthookv.dll".to_string())]);
    assert!(super::super::library_bootstrap_providers(&root, &["version.dll"]).is_empty());
    remove_fixture(&root);
}

#[test]
fn missing_sa_bootstrap_names_an_imported_provider()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-sa-provider-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let source = root.join("library").join("loader").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    fs::write(source.join("vorbisFile.dll"), b"dll").fixture("write fixture");
    let dir = state_directory(&root).join("mods").join("loader");
    fs::create_dir_all(&dir).fixture("create fixture");
    let document = serde_json::json!({
        "version": 1,
        "id": "loader",
        "package": "x",
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": []
    });
    fs::write(dir.join("mod.json"), serde_json::to_string(&document).fixture("json"))
        .fixture("write fixture");

    let report = collect_doctor_report(&root).fixture("doctor report");
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.id == "bootstrap.vorbisFile.dll.missing")
        .fixture("missing loader finding");
    assert!(
        finding.detail.contains("imported mod `loader`"),
        "detail: {}",
        finding.detail
    );
    remove_fixture(&root);
}

#[test]
fn doctor_reports_missing_runtime_layer_files_for_the_active_profile()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-runtime-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
        .fixture("write fixture");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
            root.join("source").display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = crate::prelude::ProfileJson {
        name: "default".to_string(),
        ..Default::default()
    };
    profile.mods.push(crate::prelude::ProfileModEntry {
        id: "m".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

    let report = collect_doctor_report(&root).fixture("doctor");
    let missing = report.findings.iter().find(|finding| finding.id == "runtime-layer-missing").fixture("a missing runtime file is reported");
    assert_eq!(missing.title, "d3d9.dll is not in the game folder");
    assert_eq!(missing.install_from.as_deref(), Some("m"), "the window offers to install it from there");
    assert!(
        report.summary.warnings >= 1,
        "the summary counts findings appended after the adapter report: {:?}",
        report.summary
    );

    let mut seeded = vec![Finding {
        id: "adapter-runtime".to_string(),
        severity: Severity::Warning,
        category: "runtime".to_string(),
        title: "d3d9.dll is missing".to_string(),
        detail: String::new(),
        evidence: Vec::new(),
        suppressed: false,
        put_aside: false,
        fact: None,
        install_from: None,
        suggested_fix: None,
    }];
    collect_runtime_layer_findings(&root, &root, &mut seeded);
    assert!(
        !seeded
            .iter()
            .any(|finding| finding.id == "runtime-layer-missing"),
        "a file another finding already names is not repeated"
    );
    assert_eq!(seeded.first().and_then(|finding| return finding.install_from.as_deref()), Some("m"), "but that finding says where it is");

    fs::write(root.join("d3d9.dll"), b"proxy").fixture("install fixture");
    let report = collect_doctor_report(&root).fixture("doctor again");
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.id == "runtime-layer-missing"),
        "an installed identical file clears the finding"
    );
    // Windows can report DirectoryNotEmpty while a just-read fixture or its
    // hash-cache entry is still being finalized. A failing cleanup here
    // fails the test, so retry it instead of asserting once.
    let mut removed = false;
    for _ in 0..WAIT_ATTEMPTS
    {
        if fs::remove_dir_all(&root).is_ok()
        {
            removed = true;
            break;
        }
        std::thread::yield_now();
    }
    assert!(removed, "test fixture directory could not be removed");
}
