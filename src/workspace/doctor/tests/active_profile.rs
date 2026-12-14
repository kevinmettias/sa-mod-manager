//! Tests for findings about winner overrides and profile root sources.

use super::*;

#[test]
fn doctor_reports_unresolvable_winner_overrides()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-winner-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("a").join("source");
    fs::create_dir_all(source.join("files")).expect("create fixture");
    fs::write(source.join("files").join("x.cs"), b"x").expect("write fixture");
    fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
    fs::create_dir_all(state.join("profiles")).expect("create fixture");
    fs::write(
        state.join("mods").join("a").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"modloader/A","kind":"modloader","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    fs::write(
        state.join("profiles").join("default.json"),
        format!(
            r#"{{"version":1,"name":"default","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/*/x.cs":"b"}}}}"#,
            state
                .join("mods")
                .join("a")
                .join("mod.json")
                .display()
                .to_string()
                .replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.category == "winners"));
    remove_fixture(&root);
}

#[test]
fn doctor_reports_missing_profile_root_sources()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-sources-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    ensure_state(&root).expect("create state");
    let state = state_directory(&root);
    let config_dir = state.join("mods").join("gone");
    fs::create_dir_all(&config_dir).expect("create fixture");
    let missing_source = state.join("library").join("gone").join("source");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"modloader/Gone","kind":"modloader","enabled":true,"optional":false}}]}}"#,
            missing_source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    fs::write(
        state.join("profiles").join("default.json"),
        format!(
            r#"{{"version":1,"name":"default","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report.findings.iter().any(|finding| {
        finding.id == "profile.missing_source" && finding.title.contains("gone")
    }));
    remove_fixture(&root);
}

#[test]
fn doctor_checks_the_source_of_an_optional_selected_root()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-optional-source-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    ensure_state(&root).expect("create state");
    let state = state_directory(&root);
    let config_dir = state.join("mods").join("optional-gone");
    fs::create_dir_all(&config_dir).expect("create fixture");
    let missing_source = state.join("library").join("optional-gone").join("source");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"optional-gone","package":"x","source_root":"{}","enabled":true,"included_options":["1080p +"],"install_roots":[{{"source":"1080p +/fonts.dat","target":"modloader/OptionalGone","kind":"modloader","enabled":true,"optional":true}}],"available_options":["1080p +"]}}"#,
            missing_source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    fs::write(
        state.join("profiles").join("default.json"),
        format!(
            r#"{{"version":1,"name":"default","mods":[{{"id":"optional-gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report.findings.iter().any(|finding| {
        finding.id == "profile.missing_source" && finding.title.contains("optional-gone")
    }));
    remove_fixture(&root);
}
