//! Host-validated calls to a package-contributed save strategy plugin.

use super::slot_scan::{SaveFile, modified_unix};
use crate::capabilities::SaveStrategyPlugin;
use crate::prelude::*;

fn contained_file(
    strategy: &SaveStrategyPlugin,
    root: &Path,
    relative_text: &str,
) -> Result<PathBuf, AppError>
{
    let invalid = |reason: &str| return strategy.invalid_answer(reason);
    if relative_text.trim().is_empty()
    {
        return Err(invalid("save path must not be empty"));
    }
    let relative = crate::parsing::path_from_package_root(relative_text)
        .map_err(|reason| return invalid(&format!("save path `{relative_text}`: {reason}")))?;
    if relative.as_os_str().is_empty()
    {
        return Err(invalid("save path must name a file under the save root"));
    }
    let candidate = root.join(&relative);
    let root_canonical =
        fs::canonicalize(root).map_err(|reason| return invalid(&format!("save root: {reason}")))?;
    let candidate_canonical = fs::canonicalize(&candidate)
        .map_err(|reason| return invalid(&format!("save path `{relative_text}`: {reason}")))?;
    if !candidate_canonical.starts_with(&root_canonical)
    {
        return Err(invalid(&format!("save path `{relative_text}` escapes the save root")));
    }
    if !candidate_canonical.is_file()
    {
        return Err(invalid(&format!("save path `{relative_text}` is not a file")));
    }
    return Ok(candidate);
}

/// Invoke a custom save strategy to list the save files under `root`.
pub(super) fn scan_saves_with_plugin(
    strategy: &SaveStrategyPlugin,
    root: &Path,
) -> Result<Vec<SaveFile>, AppError>
{
    let response = strategy.invoke(root, "scan", serde_json::Map::new())?;
    let invalid = |reason: &str| return strategy.invalid_answer(reason);
    let Some(entries) = response.get("saves").and_then(serde_json::Value::as_array) else
    {
        return Err(invalid("response must have a `saves` array"));
    };
    let mut saves = Vec::new();
    for entry in entries
    {
        let Some(object) = entry.as_object() else
        {
            return Err(invalid("each save entry must be an object"));
        };
        let Some(path_text) = object.get("path").and_then(serde_json::Value::as_str) else
        {
            return Err(invalid("each save entry needs a string `path`"));
        };
        let candidate = contained_file(strategy, root, path_text)?;
        let slot = strategy.slot(object.get("slot"))?;
        let metadata = fs::metadata(&candidate)
            .map_err(|reason| return invalid(&format!("save entry `{path_text}`: {reason}")))?;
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
    strategy: &SaveStrategyPlugin,
    root: &Path,
) -> Result<Vec<PathBuf>, AppError>
{
    let response = strategy.invoke(root, "snapshot_candidates", serde_json::Map::new())?;
    let Some(items) = response.get("paths").and_then(serde_json::Value::as_array) else
    {
        return Err(strategy.invalid_answer("response must have a `paths` array"));
    };
    let mut paths = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(text) = item.as_str() else
        {
            return Err(strategy.invalid_answer("each snapshot path must be a string"));
        };
        paths.push(contained_file(strategy, root, text)?);
    }
    paths.sort();
    paths.dedup();
    return Ok(paths);
}

/// A candidate save folder offered to a custom save-discovery strategy.
pub(super) struct SaveRootCandidate
{
    pub(super) path: PathBuf,
    pub(super) exists: bool,
    pub(super) save_count: usize,
}

/// Ask a custom save strategy which candidate save folder to use. The host
/// validates that the chosen folder is one of the candidates it offered.
pub(super) fn select_save_root_with_plugin(
    strategy: &SaveStrategyPlugin,
    candidates: &[SaveRootCandidate],
) -> Result<PathBuf, AppError>
{
    let sandbox_root = candidates
        .iter()
        .find(|candidate| candidate.exists)
        .map(|candidate| candidate.path.as_path())
        .ok_or_else(|| return strategy.invalid_answer("no existing save folder candidate"))?;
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
    let mut payload = serde_json::Map::new();
    payload.insert("candidates".to_string(), offered.into());
    let response = strategy.invoke(sandbox_root, "discover_root", payload)?;
    let Some(chosen) = response.get("root").and_then(serde_json::Value::as_str) else
    {
        return Err(strategy.invalid_answer("response must name a string `root`"));
    };
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| candidate.path.display().to_string() == chosen)
    else
    {
        return Err(strategy.invalid_answer(&format!(
            "chose `{chosen}`, which is not an offered save folder candidate"
        )));
    };
    if !candidate.exists
    {
        return Err(strategy.invalid_answer(&format!("chose missing save folder `{chosen}`")));
    }
    return Ok(candidate.path.clone());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::SaveMatcher;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

    fn strategy(root: &Path, plugin_id: &str, response: &str) -> SaveStrategyPlugin
    {
        return SaveStrategyPlugin::new(
            stub_plugin(root, plugin_id, &["resolve_saves"], response),
            crate::model::StrategyId::parse("seventh-saves").expect("valid strategy id"),
        );
    }

    #[test]
    fn a_saves_strategy_plugin_discovers_saves_and_snapshot_candidates()
    {
        let root = test_fixture_root("saves-plugin");
        let save_root = root.join("saves");
        fs::create_dir_all(save_root.join("Profiles")).expect("create save fixture");
        fs::write(save_root.join("slot1.sav"), b"save-one").expect("write save");
        fs::write(save_root.join("Profiles/profile.cfg"), b"profile").expect("write profile");
        let scan_plugin = strategy(
            &root.join("scan-plugin"),
            "seventh.saves",
            r#"{"saves":[{"path":"slot1.sav","slot":1}]}"#,
        );
        let saves = scan_saves_with_plugin(&scan_plugin, &save_root)
            .expect("save plugin scans");
        assert_eq!(saves.len(), 1);
        let save = saves.first().expect("the plugin's save");
        assert_eq!(save.name, "slot1.sav");
        assert_eq!(save.slot, Some(1));
        assert_eq!(save.size, 8);

        let snapshot_plugin = strategy(
            &root.join("snapshot-plugin"),
            "seventh.saves-snapshot",
            r#"{"paths":["Profiles/profile.cfg"]}"#,
        );
        let paths = snapshot_candidates_with_plugin(&snapshot_plugin, &save_root)
            .expect("save plugin lists snapshot candidates");
        assert_eq!(paths, vec![save_root.join("Profiles").join("profile.cfg")]);

        let escaped = strategy(
            &root.join("escaped-plugin"),
            "seventh.escaped-saves",
            r#"{"saves":[{"path":"../outside.sav"}]}"#,
        );
        let error = scan_saves_with_plugin(&escaped, &save_root)
            .expect_err("escaping save path is refused");
        assert!(error.to_string().contains("unsafe"), "{error}");
        let error = SaveMatcher::Plugin(scan_plugin)
            .matches_file_name(&root, "slot1.sav")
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
        let response = serde_json::json!({
            "root": second.display().to_string(),
        })
        .to_string();
        let select_plugin = strategy(
            &root.join("select-plugin"),
            "seventh.saves-select",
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
            select_save_root_with_plugin(&select_plugin, &candidates)
                .expect("plugin selects offered root"),
            second
        );
        let bad_plugin = strategy(
            &root.join("bad-select"),
            "seventh.bad-select",
            r#"{"root":"Z:/not-offered"}"#,
        );
        let error = select_save_root_with_plugin(&bad_plugin, &candidates)
            .expect_err("unoffered root is refused");
        assert!(error.to_string().contains("not an offered save folder"), "{error}");

        let match_plugin = strategy(
            &root.join("match-plugin"),
            "seventh.saves-match",
            r#"{"matches":true,"slot":4}"#,
        );
        let recognised = SaveMatcher::Plugin(match_plugin)
            .recognise(&root, "slot4.sav")
            .expect("plugin matches save name")
            .expect("the name is a save");
        assert_eq!(recognised.slot, Some(4));
        remove_fixture_tree(&root);
    }
}
