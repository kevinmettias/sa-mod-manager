//! Files, commands and requests that still say the names from before.

use super::*;
use serde_json::json;

fn updated(file: &str, text: &str) -> toml::Table
{
    let mut root: toml::Table = text.parse().expect("the package file is TOML");
    update_package_file(Path::new(file), &mut root);
    return root;
}

#[test]
fn a_package_file_with_former_names_reads_as_one_with_todays()
{
    for (file, before, now) in [
        ("compatibility.toml", "[content]\nmodloader_overlay_folders = [\"a\"]", "[content]\nloader_overlay_folders = [\"a\"]"),
        ("infrastructure.toml", "[[runtime]]\nid = \"r\"\nasi = \"r.asi\"", "[[runtime]]\nid = \"r\"\nlibrary = \"r.asi\""),
        ("game.toml", "[ui]\nopeniv_scaffold = true\nopeniv_target = \"T\"", "[ui]\ntool_package_export = true\ntool_package_target = \"T\""),
        ("conflicts.toml", "[conflicts]\nstrategy = \"modloader-virtual\"", "[conflicts]\nstrategy = \"resource-identity\""),
        ("adopt.toml", "[adopt]\nstyle = \"modloader\"", "[adopt]\nstyle = \"loader-tree\""),
    ]
    {
        assert_eq!(updated(file, before), updated(file, now), "{file}");
        assert_eq!(updated(file, now), now.parse().expect("the package file is TOML"), "{file}");
    }
}

#[test]
fn a_former_name_is_only_read_in_the_file_and_table_that_had_it()
{
    let elsewhere = "[runtime]\nasi = \"r.asi\"";
    assert_eq!(updated("launch.toml", elsewhere), elsewhere.parse().expect("the package file is TOML"));
    let other_table = "[note]\nasi = \"r.asi\"";
    assert_eq!(updated("infrastructure.toml", other_table), other_table.parse().expect("the package file is TOML"));
}

#[test]
fn todays_name_wins_over_a_former_one_in_the_same_table()
{
    let root = updated("infrastructure.toml", "[runtime]\nasi = \"old\"\nlibrary = \"new\"");
    assert_eq!(root, "[runtime]\nlibrary = \"new\"".parse().expect("the package file is TOML"));
}

#[test]
fn settings_of_an_earlier_version_keep_their_values()
{
    let mut settings = json!({ "modloader_order_prefix": false, "theme": "dark" });
    update_settings(&mut settings);
    assert_eq!(settings, json!({ "loader_order_prefix": false, "theme": "dark" }));
}

#[test]
fn a_module_built_for_the_former_names_still_finds_them()
{
    let request = json!({ "context": { "library_names": ["a"] }, "keep_loader_config": true });
    let sent = with_first_request_names(&request);
    assert_eq!(sent.pointer("/context/asi_names"), Some(&json!(["a"])));
    assert_eq!(sent.pointer("/context/library_names"), Some(&json!(["a"])));
    assert_eq!(sent.get("keep_modloader_ini"), Some(&json!(true)));
    let plain = json!({ "bytes_hex": "00" });
    assert!(matches!(with_first_request_names(&plain), Cow::Borrowed(_)), "a request without them is not copied");
}

#[test]
fn a_script_reads_a_report_by_either_name()
{
    let report = with_first_report_names(json!({
        "loader_conflicts": [{ "asset": "a.dff" }],
        "matches": [{ "providers": [{ "loader_mod_folder": "m", "loader_priority": 3 }] }],
    }));
    assert_eq!(report.pointer("/modloader_conflicts/0/asset"), Some(&json!("a.dff")));
    assert_eq!(report.pointer("/loader_conflicts/0/asset"), Some(&json!("a.dff")));
    assert_eq!(report.pointer("/matches/0/providers/0/modloader_folder"), Some(&json!("m")));
    assert_eq!(report.pointer("/matches/0/providers/0/modloader_priority"), Some(&json!(3)));
    assert!(report.get("modloader_ignored").is_none(), "nothing is made up");
}

#[test]
fn a_script_with_former_commands_and_flags_still_runs()
{
    let line = |text: &str| -> Vec<String> { return text.split(' ').map(str::to_string).collect() };
    for (before, now) in [
        ("modloader prune --dry-run", "loader prune --dry-run"),
        ("oiv inspect a.oiv", "tool-package inspect a.oiv"),
        ("help oiv", "help tool-package"),
        ("prepare-run main --no-modloader-profile", "prepare-run main --no-loader-profile"),
        ("mod remove modloader", "mod remove modloader"),
    ]
    {
        assert_eq!(current_arguments(line(before)), line(now), "{before}");
    }
}
