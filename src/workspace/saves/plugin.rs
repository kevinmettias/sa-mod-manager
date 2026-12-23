//! Host-validated calls to a package-contributed save strategy plugin.

use super::slot_scan::{SaveFile, modified_unix};
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::model::{StrategyConcern, StrategyId};
use crate::prelude::*;

fn invoke_saves_plugin(
    plugin: &ExternalPluginSpec,
    strategy_id: &StrategyId,
    sandbox_root: &Path,
    payload: serde_json::Value,
) -> Result<serde_json::Value, AppError>
{
    if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolveSaves)
    {
        return Err(AppError::Usage(format!(
            "saves strategy `{strategy_id}` plugin `{}` does not declare `resolve_saves`",
            plugin.id
        )));
    }
    return crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        sandbox_root,
        crate::capabilities::PluginOperation::ResolveSaves.id(),
        &payload,
    );
}

fn contained_file(
    plugin_id: &str,
    strategy_id: &StrategyId,
    root: &Path,
    relative_text: &str,
) -> Result<PathBuf, AppError>
{
    let invalid = |reason: String| {
        return AppError::Usage(format!(
            "plugin `{plugin_id}` save strategy `{strategy_id}`: {reason}"
        ));
    };
    if relative_text.trim().is_empty()
    {
        return Err(invalid("save path must not be empty".to_string()));
    }
    let relative = crate::parsing::path_from_package_root(relative_text)
        .map_err(|reason| return invalid(format!("save path `{relative_text}`: {reason}")))?;
    if relative.as_os_str().is_empty()
    {
        return Err(invalid("save path must name a file under the save root".to_string()));
    }
    let candidate = root.join(&relative);
    let root_canonical = fs::canonicalize(root)
        .map_err(|reason| return invalid(format!("save root: {reason}")))?;
    let candidate_canonical = fs::canonicalize(&candidate)
        .map_err(|reason| return invalid(format!("save path `{relative_text}`: {reason}")))?;
    if !candidate_canonical.starts_with(&root_canonical)
    {
        return Err(invalid(format!(
            "save path `{relative_text}` escapes the save root"
        )));
    }
    if !candidate_canonical.is_file()
    {
        return Err(invalid(format!("save path `{relative_text}` is not a file")));
    }
    return Ok(candidate);
}

/// Invoke a custom save strategy to list the save files under `root`.
pub(crate) fn scan_saves_with_plugin(
    plugin: &ExternalPluginSpec,
    root: &Path,
    strategy_id: &StrategyId,
) -> Result<Vec<SaveFile>, AppError>
{
    let response = invoke_saves_plugin(
        plugin,
        strategy_id,
        root,
        serde_json::json!({
            "strategy": strategy_id.as_str(),
            "action": "scan",
        }),
    )?;
    let invalid = |reason: String| {
        return AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}`: {reason}",
            plugin.id
        ));
    };
    let Some(entries) = response.get("saves").and_then(serde_json::Value::as_array) else
    {
        return Err(invalid("response must have a `saves` array".to_string()));
    };
    let mut saves = Vec::new();
    for entry in entries
    {
        let Some(object) = entry.as_object() else
        {
            return Err(invalid("each save entry must be an object".to_string()));
        };
        let Some(path_text) = object.get("path").and_then(serde_json::Value::as_str) else
        {
            return Err(invalid("each save entry needs a string `path`".to_string()));
        };
        let candidate = contained_file(plugin.id.as_str(), strategy_id, root, path_text)?;
        let slot = match object.get("slot")
        {
            None | Some(serde_json::Value::Null) => None,
            Some(value) =>
            {
                let Some(slot) = value.as_u64() else
                {
                    return Err(invalid(format!(
                        "save entry `{path_text}` slot must be an unsigned integer"
                    )));
                };
                let Ok(slot) = u32::try_from(slot) else
                {
                    return Err(invalid(format!(
                        "save entry `{path_text}` slot is out of range"
                    )));
                };
                Some(slot)
            }
        };
        let metadata = fs::metadata(&candidate)
            .map_err(|reason| return invalid(format!("save entry `{path_text}`: {reason}")))?;
        let name = candidate
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        saves.push(SaveFile {
            name,
            path: candidate.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
            slot,
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    saves.dedup_by(|left, right| left.path == right.path);
    return Ok(saves);
}

/// Invoke a custom save strategy for the files its snapshots capture.
pub(crate) fn snapshot_candidates_with_plugin(
    plugin: &ExternalPluginSpec,
    root: &Path,
    strategy_id: &StrategyId,
) -> Result<Vec<PathBuf>, AppError>
{
    let response = invoke_saves_plugin(
        plugin,
        strategy_id,
        root,
        serde_json::json!({
            "strategy": strategy_id.as_str(),
            "action": "snapshot_candidates",
        }),
    )?;
    let Some(items) = response.get("paths").and_then(serde_json::Value::as_array) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}`: response must have a `paths` array",
            plugin.id
        )));
    };
    let mut paths = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(text) = item.as_str() else
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` save strategy `{strategy_id}`: each snapshot path must be a string",
                plugin.id
            )));
        };
        paths.push(contained_file(plugin.id.as_str(), strategy_id, root, text)?);
    }
    paths.sort();
    paths.dedup();
    return Ok(paths);
}

/// A candidate save folder offered to a custom save-discovery strategy.
pub(crate) struct SaveRootCandidate
{
    pub(crate) path: PathBuf,
    pub(crate) exists: bool,
    pub(crate) save_count: usize,
}

/// Ask a custom save strategy which candidate save folder to use. The host
/// validates that the chosen folder is one of the candidates it offered.
pub(crate) fn select_save_root_with_plugin(
    plugin: &ExternalPluginSpec,
    strategy_id: &StrategyId,
    candidates: &[SaveRootCandidate],
) -> Result<PathBuf, AppError>
{
    let sandbox_root = candidates
        .iter()
        .find(|candidate| candidate.exists)
        .map(|candidate| candidate.path.as_path())
        .ok_or_else(|| {
            return AppError::Usage(format!(
                "plugin `{}` save strategy `{strategy_id}`: no existing save folder candidate",
                plugin.id
            ));
        })?;
    let offered: Vec<serde_json::Value> = candidates
        .iter()
        .map(|candidate| {
            return serde_json::json!({
                "path": candidate.path.display().to_string(),
                "exists": candidate.exists,
                "save_count": candidate.save_count,
            });
        })
        .collect();
    let response = invoke_saves_plugin(
        plugin,
        strategy_id,
        sandbox_root,
        serde_json::json!({
            "strategy": strategy_id.as_str(),
            "action": "discover_root",
            "candidates": offered,
        }),
    )?;
    let Some(chosen) = response.get("root").and_then(serde_json::Value::as_str) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}`: response must name a string `root`",
            plugin.id
        )));
    };
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| candidate.path.display().to_string() == chosen)
    else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}` chose `{chosen}`, which is not an offered save folder candidate",
            plugin.id
        )));
    };
    if !candidate.exists
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}` chose missing save folder `{chosen}`",
            plugin.id
        )));
    }
    return Ok(candidate.path.clone());
}

/// Whether `name` is a save file under `spec`, including a package-contributed
/// save strategy invoked with `game_root` as its contained sandbox root.
pub(crate) fn save_spec_matches_file_name(game_root: &Path, spec: &SaveSpec, name: &str) -> bool
{
    match &spec.strategy
    {
        Some(crate::game::SaveStrategy::Custom(strategy_text)) =>
        {
            let Ok(strategy_id) = crate::model::StrategyId::parse(strategy_text) else
            {
                return false;
            };
            let catalogs = crate::capabilities::PackageCatalogs::from_platform();
            let Some(plugin) = (match crate::capabilities::global_strategy_plugin(
                crate::model::StrategyConcern::Saves,
                &strategy_id,
                &catalogs,
            )
            {
                Ok(plugin) => plugin,
                Err(error) =>
                {
                    crate::logging::log_warn!("{error}");
                    return false;
                }
            })
            else
            {
                return false;
            };
            return match_save_name_with_plugin(&plugin, game_root, &strategy_id, name)
                .is_ok_and(|(matches, _)| return matches);
        }
        _ => return spec.matches_file_name(name),
    }
}

/// Ask a custom save strategy whether `name` is a save file and its slot.
pub(crate) fn match_save_name_with_plugin(
    plugin: &ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &StrategyId,
    name: &str,
) -> Result<(bool, Option<u32>), AppError>
{
    let response = invoke_saves_plugin(
        plugin,
        strategy_id,
        game_root,
        serde_json::json!({
            "strategy": strategy_id.as_str(),
            "action": "matches_name",
            "name": name,
        }),
    )?;
    let Some(matches) = response.get("matches").and_then(serde_json::Value::as_bool) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` save strategy `{strategy_id}`: response must have a boolean `matches`",
            plugin.id
        )));
    };
    let slot = match response.get("slot")
    {
        None | Some(serde_json::Value::Null) => None,
        Some(value) =>
        {
            let Some(slot) = value.as_u64() else
            {
                return Err(AppError::Usage(format!(
                    "plugin `{}` save strategy `{strategy_id}`: `slot` must be an unsigned integer",
                    plugin.id
                )));
            };
            let Ok(slot) = u32::try_from(slot) else
            {
                return Err(AppError::Usage(format!(
                    "plugin `{}` save strategy `{strategy_id}`: `slot` is out of range",
                    plugin.id
                )));
            };
            Some(slot)
        }
    };
    return Ok((matches, slot));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

    #[test]
    fn a_saves_strategy_plugin_discovers_saves_and_snapshot_candidates()
    {
        let root = test_fixture_root("saves-plugin");
        let save_root = root.join("saves");
        fs::create_dir_all(save_root.join("Profiles")).expect("create save fixture");
        fs::write(save_root.join("slot1.sav"), b"save-one").expect("write save");
        fs::write(save_root.join("Profiles/profile.cfg"), b"profile").expect("write profile");
        let strategy_id = crate::model::StrategyId::parse("seventh-saves").expect("valid strategy id");
        let scan_plugin = stub_plugin(
            &root.join("scan-plugin"),
            "seventh.saves",
            &["resolve_saves"],
            r#"{"saves":[{"path":"slot1.sav","slot":1}]}"#,
        );
        let saves = scan_saves_with_plugin(&scan_plugin, &save_root, &strategy_id)
            .expect("save plugin scans");
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "slot1.sav");
        assert_eq!(saves[0].slot, Some(1));
        assert_eq!(saves[0].size, 8);

        let snapshot_plugin = stub_plugin(
            &root.join("snapshot-plugin"),
            "seventh.saves-snapshot",
            &["resolve_saves"],
            r#"{"paths":["Profiles/profile.cfg"]}"#,
        );
        let paths = snapshot_candidates_with_plugin(&snapshot_plugin, &save_root, &strategy_id)
            .expect("save plugin lists snapshot candidates");
        assert_eq!(paths, vec![save_root.join("Profiles").join("profile.cfg")]);

        let escaped = stub_plugin(
            &root.join("escaped-plugin"),
            "seventh.escaped-saves",
            &["resolve_saves"],
            r#"{"saves":[{"path":"../outside.sav"}]}"#,
        );
        let error = scan_saves_with_plugin(&escaped, &save_root, &strategy_id)
            .expect_err("escaping save path is refused");
        assert!(error.to_string().contains("unsafe"), "{error}");
        let error = match_save_name_with_plugin(
            &scan_plugin,
            &root,
            &strategy_id,
            "slot1.sav",
        )
        .expect_err("scan response has no matches verdict");
        assert!(error.to_string().contains("boolean `matches`"), "{error}");
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_saves_strategy_plugin_selects_an_offered_root_and_matches_names()
    {
        let root = test_fixture_root("saves-plugin-root");
        let first = root.join("first");
        let second = root.join("second");
        fs::create_dir_all(&first).expect("create first root");
        fs::create_dir_all(&second).expect("create second root");
        fs::write(second.join("slot2.sav"), b"save").expect("write save");
        let strategy_id = crate::model::StrategyId::parse("seventh-saves").expect("valid strategy id");
        let response = serde_json::json!({
            "root": second.display().to_string(),
        })
        .to_string();
        let select_plugin = stub_plugin(
            &root.join("select-plugin"),
            "seventh.saves-select",
            &["resolve_saves"],
            &response,
        );
        let candidates = vec![
            SaveRootCandidate {
                path: first.clone(),
                exists: true,
                save_count: 0,
            },
            SaveRootCandidate {
                path: second.clone(),
                exists: true,
                save_count: 1,
            },
        ];
        assert_eq!(
            select_save_root_with_plugin(&select_plugin, &strategy_id, &candidates)
                .expect("plugin selects offered root"),
            second
        );
        let bad_plugin = stub_plugin(
            &root.join("bad-select"),
            "seventh.bad-select",
            &["resolve_saves"],
            r#"{"root":"Z:/not-offered"}"#,
        );
        let error = select_save_root_with_plugin(&bad_plugin, &strategy_id, &candidates)
            .expect_err("unoffered root is refused");
        assert!(error.to_string().contains("not an offered save folder"), "{error}");

        let match_plugin = stub_plugin(
            &root.join("match-plugin"),
            "seventh.saves-match",
            &["resolve_saves"],
            r#"{"matches":true,"slot":4}"#,
        );
        let (matches, slot) =
            match_save_name_with_plugin(&match_plugin, &root, &strategy_id, "slot4.sav")
                .expect("plugin matches save name");
        assert!(matches);
        assert_eq!(slot, Some(4));
        remove_fixture_tree(&root);
    }
}
