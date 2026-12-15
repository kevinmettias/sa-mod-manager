// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
/// A support report quotes the last 200 log lines and lists eight fixtures.
const LOG_TAIL_LINES: usize = 200;
#[cfg(test)]
const SAMPLE_FILE_COUNT: usize = 8;
use crate::prelude::{
    AppError, Path, Serialize, discover_install_at, fs, read_active_profile, read_deploy_history,
    state_directory, unix_now, write_text_atomic,
};
use crate::workspace::{
    collect_bootstrap_installs, collect_bootstrap_plan, collect_completion_gate,
    collect_doctor_report, collect_special_k_status,
    collect_state_report, collect_steam_status, default_special_k_roots, profile_online_policy, steam_instance_names,
};

/// What a support bundle wrote, for the CLI's text and JSON output.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SupportBundleReport
{
    pub(crate) output: String,
    pub(crate) files: Vec<String>,
}

/// Write a read-only diagnosis folder for one game installation: the durable
/// state report, the full doctor findings, environment facts from Steam and
/// Special K, the manager log tail, and a short README. No mod source files are
/// copied, and nothing in the game folder is modified.
pub(crate) fn write_support_bundle(
    game_root: &Path,
    output: &Path,
) -> Result<SupportBundleReport, AppError>
{
    fs::create_dir_all(output)?;
    let mut files = Vec::new();

    let state = collect_state_report(game_root)?;
    let write_json_value_6 = write_json(output, "state.json", &state);
    files.push(write_json_value_6?);

    let doctor = collect_doctor_report(game_root)?;
    let write_json_value_5 = write_json(output, "doctor.json", &doctor);
    files.push(write_json_value_5?);

    let profile = read_active_profile(game_root);
    let gate = collect_completion_gate(game_root, &profile)?;
    let write_json_value_4 = write_json(output, "gate.json", &gate);
    files.push(write_json_value_4?);

    if let Ok(provenance) = super::provenance::collect_provenance_report(game_root)
    {
        let write_json_value_3 = write_json(output, "provenance.json", &provenance);
        files.push(write_json_value_3?);
    }

    // The experiment record is best-effort: a bundle is still useful when the
    // active profile cannot be resolved.
    if let Ok(experiment) =
        super::experiment::collect_experiment_record(game_root, &profile)
    {
        let write_json_value_2 = write_json(output, "experiment.json", &experiment);
        files.push(write_json_value_2?);
    }

    let environment = collect_environment(game_root);
    let write_json_value = write_json(output, "environment.json", &environment);
    files.push(write_json_value?);

    let write_log_tail_value = write_log_tail(game_root, output);
    files.push(write_log_tail_value?);
    files.push(write_readme(output)?);

    return Ok(SupportBundleReport {
        output: output.display().to_string(),
        files,
    });
}

fn write_json<Payload: Serialize>(
    output: &Path,
    name: &str,
    value: &Payload,
) -> Result<String, AppError>
{
    let path = output.join(name);
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::Tool(format!("serialize support {name}: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path.display().to_string());
}

fn collect_environment(game_root: &Path) -> serde_json::Value
{
    let active_profile = read_active_profile(game_root);
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let online_policy = profile_online_policy(game_root, &active_profile)
        .ok()
        .map(|policy| policy.policy_name().to_string());
    let steam = collect_steam_status(&[(String::from("root"), game_root.to_path_buf())]);
    let instances = steam_instance_names(&steam);
    let special_k = default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir())
        .and_then(|root| collect_special_k_status(&root, &instances).ok());
    let bootstrap_plan = collect_bootstrap_plan(game_root, &active_profile).ok();
    return serde_json::json!({
        "manager_version": env!("CARGO_PKG_VERSION"),
        "generated_unix": unix_now(),
        "game_root": game_root.display().to_string(),
        "active_profile": active_profile,
        "adapter": adapter.map(|adapter| adapter.as_str()),
        "online_policy": online_policy,
        "steam": steam,
        "special_k": special_k,
        "journals": journal_entries(game_root),
        "deploy_history": read_deploy_history(game_root),
        "bootstrap_plan": bootstrap_plan,
        "bootstrap_installs": collect_bootstrap_installs(game_root),
    });
}

fn write_log_tail(game_root: &Path, output: &Path) -> Result<String, AppError>
{
    let log_path = state_directory(game_root)
        .join("logs")
        .join("sa-mod-manager.log");
    let path = output.join("logs.txt");
    let text = match fs::read_to_string(&log_path) {
        Ok(text) => log_tail_text(&text),
        Err(_) => "(no diagnostics logged yet for this game folder)\n".to_string(),
    };
    write_text_atomic(&path, &text)?;
    return Ok(path.display().to_string());
}

/// The last 200 lines of a manager log, keeping a trailing newline.
fn log_tail_text(text: &str) -> String
{
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(LOG_TAIL_LINES);
    let mut tail = lines.get(start..).unwrap_or_default().join("\n");
    tail.push('\n');
    return tail;
}

fn write_readme(output: &Path) -> Result<String, AppError>
{
    let path = output.join("README.txt");
    let text = "SA Mod Manager support bundle\n\
        ============================\n\n\
        This folder is a read-only diagnosis snapshot: the durable state report,\n\
        the full doctor findings, environment facts read from Steam and Special K,\n\
        the manager log tail, and the journal inventory. No mod source files are\n\
        copied and nothing in the game folder was modified.\n\n\
        state.json        profile, mods, priorities, conflicts, saves, last run\n\
        doctor.json       full health findings with severities\n\
        gate.json         per-game completion gate rungs and summary\n\
        provenance.json  library import identity, release/source, versions\n\
        experiment.json   profile/environment/save/mod identity and digest\n\
        environment.json  manager version, game root, online policy, Steam,\n\
                          Special K (when installed), journals\n\
        logs.txt          last 200 lines of the manager log\n";
    write_text_atomic(&path, text)?;
    return Ok(path.display().to_string());
}

fn journal_entries(game_root: &Path) -> Vec<serde_json::Value>
{
    let journals = state_directory(game_root).join("journals");
    let Ok(entries) = fs::read_dir(journals) else {
        return Vec::new();
    };
    let mut journals: Vec<serde_json::Value> = entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            return Some(serde_json::json!({
                "name": entry.file_name().to_str()?,
                "bytes": metadata.len(),
                "modified_unix": metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0),
            }));
        })
        .collect();
    journals.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
    return journals;
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{ProfileJson, write_profile_json};
    use std::env;


    #[test]
    fn a_support_bundle_contains_state_doctor_environment_and_logs()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-support-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");

        let output = root.join("bundle");
        let report = write_support_bundle(&root, &output).fixture("write bundle");
        assert_eq!(report.files.len(), SAMPLE_FILE_COUNT);
        for name in a_support_bundle_contains_state_doctor_environment_and_logs_cases()
        {
            let path = output.join(name);
            assert!(path.is_file(), "missing {name}");
        }
        let environment: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(output.join("environment.json")).fixture("read environment"),
        )
        .fixture("parse environment");
        assert_eq!(
            environment.get("manager_version").and_then(serde_json::Value::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert!(environment.get("journals").is_some_and(serde_json::Value::is_array));
        assert!(environment.get("bootstrap_plan").is_some_and(serde_json::Value::is_object));
        let doctor: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(output.join("doctor.json")).fixture("read doctor"),
        )
        .fixture("parse doctor");
        assert!(doctor.get("findings").is_some_and(serde_json::Value::is_array));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_support_bundle_contains_state_doctor_environment_and_logs`, declared apart from the logic that reads them.
    fn a_support_bundle_contains_state_doctor_environment_and_logs_cases() -> Vec<&'static str>
    {
        return vec!["state.json", "doctor.json", "gate.json", "provenance.json", "experiment.json", "environment.json", "logs.txt", "README.txt",];
    }
}
