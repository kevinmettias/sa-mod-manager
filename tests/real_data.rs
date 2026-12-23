//! Opt-in end-to-end acceptance checks against copies of the owner's real
//! saves. Every check skips and says why when its environment variable is not
//! set; no save, image or screenshot is ever committed.

mod harness;

use harness::{binary, temp_root};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn env_path(name: &str) -> Option<PathBuf>
{
    return std::env::var_os(name)
        .filter(|value| !value.as_os_str().is_empty())
        .map(PathBuf::from);
}

fn repo_packages() -> PathBuf
{
    return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
}

fn scratch_config(root: &Path) -> PathBuf
{
    let config = root.join("manager-config.json");
    let packages = repo_packages().display().to_string();
    let text = serde_json::json!({ "package_roots": [packages] }).to_string();
    fs::write(&config, text).expect("write scratch config");
    return config;
}

fn run_save_checked(
    root: &Path,
    config: &Path,
    game_root: Option<&Path>,
    arguments: &[String],
) -> serde_json::Value
{
    let mut command = Command::new(binary());
    command.current_dir(root);
    command.env("SA_MOD_MANAGER_CONFIG", config);
    command.env("SA_MOD_MANAGER_NO_METADATA_FETCH", "1");
    command.env("SA_MOD_MANAGER_LOG_DIR", root.join("logs"));
    command.env("SA_MOD_MANAGER_STATE_BACKUP_ROOT", root.join("state-backups"));
    if let Some(game_root) = game_root
    {
        command.env("SA_MOD_MANAGER_GAME_ROOT", game_root);
    }
    command.args(arguments);
    let output = command.output().expect("run the built manager binary");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success(),
        "command {arguments:?} failed:\n{text}"
    );
    return serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("command {arguments:?} did not print JSON ({err}):\n{text}"));
}

fn copy_matching_saves(source: &Path, target: &Path, predicate: impl Fn(&str) -> bool) -> Vec<PathBuf>
{
    fs::create_dir_all(target).expect("create copied-save folder");
    let entries = fs::read_dir(source).unwrap_or_else(|err| panic!("read {}: {err}", source.display()));
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            return path.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| return predicate(name));
        })
        .collect();
    paths.sort();
    let mut copied = Vec::new();
    for path in paths
    {
        let destination = target.join(path.file_name().expect("a save has a file name"));
        fs::copy(&path, &destination).expect("copy a real save for reading");
        copied.push(destination);
    }
    return copied;
}

fn field_value<'a>(layout: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value>
{
    return layout
        .get("fields")
        .and_then(serde_json::Value::as_array)
        .and_then(|fields| {
            fields.iter().find(|field| {
                return field.get("path").and_then(serde_json::Value::as_str) == Some(path);
            })
        })
        .and_then(|field| field.get("value"));
}

fn category<'a>(report: &'a serde_json::Value, id: &str) -> &'a serde_json::Value
{
    return report
        .get("categories")
        .and_then(serde_json::Value::as_array)
        .and_then(|categories| {
            categories.iter().find(|category| {
                return category.get("id").and_then(serde_json::Value::as_str) == Some(id);
            })
        })
        .unwrap_or_else(|| panic!("progress report has no category `{id}`: {report}"));
}

fn command_arguments(parts: &[&str]) -> Vec<String>
{
    return parts.iter().map(|part| return (*part).to_owned()).collect();
}

fn first_root_from_env(name: &str) -> Option<PathBuf>
{
    let value = std::env::var_os(name)?;
    return std::env::split_paths(&value)
        .filter(|path| !path.as_os_str().is_empty())
        .next();
}

#[test]
fn real_data_sr2_saves_route_progress_and_map()
{
    let (Some(saves_folder), Some(game_root)) = (
        env_path("SA_MOD_MANAGER_REAL_SR2_SAVES"),
        first_root_from_env("SA_MOD_MANAGER_REAL_SR2_ROOTS"),
    )
    else
    {
        eprintln!(
            "real_data sr2: skipped (set SA_MOD_MANAGER_REAL_SR2_SAVES and SA_MOD_MANAGER_REAL_SR2_ROOTS)"
        );
        return;
    };
    let root = temp_root("real-data-sr2");
    let config = scratch_config(&root);
    let saves = copy_matching_saves(
        &saves_folder,
        &root.join("saves"),
        |name| return name.to_ascii_lowercase().ends_with(".bbsave"),
    );
    assert!(!saves.is_empty(), "no .bbsave in {}", saves_folder.display());
    for save in &saves
    {
        let save_arg = save.display().to_string();
        let layout = run_save_checked(
            &root,
            &config,
            Some(&game_root),
            &command_arguments(&["saves", "layout", &save_arg, "--json"]),
        );
        assert_eq!(layout["format"], "bbsave", "{}", save.display());
        assert_eq!(
            layout["checksum"]["verified"], true,
            "{} stored CRC must verify",
            save.display()
        );
        let percent = field_value(&layout, "progress.percent_complete")
            .cloned()
            .unwrap_or_else(|| panic!("{} has no progress.percent_complete field", save.display()));

        let progress = run_save_checked(
            &root,
            &config,
            Some(&game_root),
            &command_arguments(&["progress", &save_arg, "--json"]),
        );
        assert_eq!(progress["game_percent"], percent, "{}", save.display());
        let cds = category(&progress, "cds");
        assert_eq!(cds["total"], 50, "{}", save.display());
        assert_eq!(cds["unknown"], 50, "{}", save.display());
        assert_eq!(cds["done"], 0, "{}", save.display());
        assert_eq!(cds["missing"], 0, "{}", save.display());

        let map = run_save_checked(
            &root,
            &config,
            Some(&game_root),
            &command_arguments(&["map", &save_arg, "--json"]),
        );
        assert_eq!(map["calibrated"], false, "{}", save.display());
        assert!(
            map["uncalibrated_reason"].as_str().is_some_and(|reason| return !reason.is_empty()),
            "{} must say why the SR2 map is uncalibrated: {map}",
            save.display()
        );
        let markers = map["markers"]
            .as_array()
            .unwrap_or_else(|| panic!("{} map has no markers array", save.display()));
        assert_eq!(markers.len(), 50, "{}", save.display());
        assert!(
            markers
                .iter()
                .all(|marker| return marker["state"] == "unknown"),
            "{} CD markers should be unknown until SR2 save state is mapped: {map}",
            save.display()
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn real_data_gta_sa_saves_evaluate_progress_and_map()
{
    let Some(saves_folder) = env_path("SA_MOD_MANAGER_REAL_SA_SAVES")
    else
    {
        eprintln!("real_data gta-sa: skipped (SA_MOD_MANAGER_REAL_SA_SAVES is not set)");
        return;
    };
    let game_root = env_path("SA_MOD_MANAGER_REAL_SA_GAME_ROOT")
        .or_else(|| env_path("SA_MOD_MANAGER_REAL_SA_ROOT"));
    let root = temp_root("real-data-gta-sa");
    let config = scratch_config(&root);
    let saves = copy_matching_saves(
        &saves_folder,
        &root.join("saves"),
        |name| {
            return name.to_ascii_lowercase().ends_with(".b")
                && !name.to_ascii_lowercase().ends_with(".bbsave");
        },
    );
    assert!(!saves.is_empty(), "no GTA SA .b save in {}", saves_folder.display());
    for save in &saves
    {
        let save_arg = save.display().to_string();
        let progress = run_save_checked(
            &root,
            &config,
            game_root.as_deref(),
            &command_arguments(&["progress", &save_arg, "--json"]),
        );
        let categories = progress["categories"]
            .as_array()
            .unwrap_or_else(|| panic!("{} progress has no categories", save.display()));
        let totals = [
            ("tags", 100),
            ("snapshots", 50),
            ("horseshoes", 50),
            ("oysters", 50),
            ("unique_stunt_jumps", 70),
        ];
        assert_eq!(categories.len(), totals.len(), "{}", save.display());
        for (id, total) in totals
        {
            assert_eq!(category(&progress, id)["total"], total, "{}: {id}", save.display());
        }
        if let Some(game_root) = game_root.as_deref()
        {
            let map = run_save_checked(
                &root,
                &config,
                Some(game_root),
                &command_arguments(&["map", &save_arg, "--json"]),
            );
            assert_eq!(map["calibrated"], true, "{}", save.display());
            let markers = map["markers"]
                .as_array()
                .unwrap_or_else(|| panic!("{} map has no markers array", save.display()));
            assert!(!markers.is_empty(), "{} map placed no markers", save.display());
            assert!(
                markers.iter().all(|marker| {
                    return marker["state"] == "done" || marker["state"] == "missing";
                }),
                "{} map markers must carry done/missing save state: {map}",
                save.display()
            );
        }
    }
    if game_root.is_none()
    {
        eprintln!(
            "real_data gta-sa: progress checked; map skipped (set SA_MOD_MANAGER_REAL_SA_GAME_ROOT to the install root)"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn real_data_gta_iv_saves_verify_layouts_and_progress()
{
    let Some(saves_folder) = env_path("SA_MOD_MANAGER_REAL_GTA_IV_SAVES")
    else
    {
        eprintln!("real_data gta-iv: skipped (SA_MOD_MANAGER_REAL_GTA_IV_SAVES is not set)");
        return;
    };
    let root = temp_root("real-data-gta-iv");
    let config = scratch_config(&root);
    let saves = copy_matching_saves(
        &saves_folder,
        &root.join("saves"),
        |name| return name.to_ascii_lowercase().starts_with("sgta4"),
    );
    assert!(!saves.is_empty(), "no SGTA4* save in {}", saves_folder.display());
    for save in &saves
    {
        let save_arg = save.display().to_string();
        let layout = run_save_checked(
            &root,
            &config,
            None,
            &command_arguments(&["saves", "layout", &save_arg, "--json"]),
        );
        assert_eq!(
            layout["checksum"]["verified"], true,
            "{} stored checksum must verify",
            save.display()
        );
        let _ = run_save_checked(
            &root,
            &config,
            None,
            &command_arguments(&["progress", &save_arg, "--json"]),
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn real_data_gta_v_saves_decrypt_and_report_title_percentage()
{
    let (Some(saves_folder), Some(game_root)) = (
        env_path("SA_MOD_MANAGER_REAL_GTA_V_SAVES"),
        env_path("SA_MOD_MANAGER_REAL_GTA_V_ROOT"),
    )
    else
    {
        eprintln!(
            "real_data gta-v: skipped (set SA_MOD_MANAGER_REAL_GTA_V_SAVES and SA_MOD_MANAGER_REAL_GTA_V_ROOT)"
        );
        return;
    };
    let root = temp_root("real-data-gta-v");
    let config = scratch_config(&root);
    let saves = copy_matching_saves(
        &saves_folder,
        &root.join("saves"),
        |name| {
            return name.to_ascii_lowercase().starts_with("sgta5")
                && !name.to_ascii_lowercase().ends_with(".bak");
        },
    );
    assert!(!saves.is_empty(), "no SGTA5* save in {}", saves_folder.display());
    for save in &saves
    {
        let save_arg = save.display().to_string();
        let layout = run_save_checked(
            &root,
            &config,
            Some(&game_root),
            &command_arguments(&["saves", "layout", &save_arg, "--json"]),
        );
        assert_eq!(
            layout["checksum"]["verified"], true,
            "{} stored checksum must verify",
            save.display()
        );
        let title = field_value(&layout, "header.title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("{} has no header.title field", save.display()));
        let progress = run_save_checked(
            &root,
            &config,
            Some(&game_root),
            &command_arguments(&["progress", &save_arg, "--json"]),
        );
        if let Some(percent) = title_percentage(title)
        {
            let reported = progress["game_percent"]
                .as_f64()
                .unwrap_or_else(|| panic!("{} reports no numeric title percentage: {progress}", save.display()));
            assert!(
                (reported - percent).abs() < 0.051,
                "{} title says {percent}%, progress reports {reported}: {progress}",
                save.display()
            );
        }
    }
    let _ = fs::remove_dir_all(&root);
}

fn title_percentage(title: &str) -> Option<f64>
{
    let start = title.find('(')?;
    let rest = title.get(start.saturating_add(1)..)?;
    let percent = rest.find('%')?;
    return rest.get(..percent)?.trim().parse::<f64>().ok();
}

#[test]
fn real_data_saints_row_3_saves_verify_layouts_and_progress()
{
    let Some(saves_folder) = env_path("SA_MOD_MANAGER_REAL_SR3_SAVES")
    else
    {
        eprintln!("real_data sr3: skipped (SA_MOD_MANAGER_REAL_SR3_SAVES is not set)");
        return;
    };
    let root = temp_root("real-data-sr3");
    let config = scratch_config(&root);
    let saves = copy_matching_saves(
        &saves_folder,
        &root.join("saves"),
        |name| return name.to_ascii_lowercase().ends_with(".sr3s_pc"),
    );
    assert!(!saves.is_empty(), "no .sr3s_pc save in {}", saves_folder.display());
    for save in &saves
    {
        let save_arg = save.display().to_string();
        let layout = run_save_checked(
            &root,
            &config,
            None,
            &command_arguments(&["saves", "layout", &save_arg, "--json"]),
        );
        assert_eq!(
            layout["checksum"]["verified"], true,
            "{} stored checksum must verify",
            save.display()
        );
        let _ = run_save_checked(
            &root,
            &config,
            None,
            &command_arguments(&["progress", &save_arg, "--json"]),
        );
    }
    let _ = fs::remove_dir_all(&root);
}
