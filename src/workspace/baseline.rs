// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the baseline diff under judgment is what this names.
#[cfg(test)]
const SAMPLE_COUNT: usize = 2;

/// One baseline-tracked file (vanilla game data). `sha256` is the truth; size
/// and mtime are informational.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BaselineFile
{
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) mtime_unix: u64,
    pub(crate) sha256: String,
}

#[derive(Serialize, Deserialize)]
struct BaselineDocument
{
    version: u32,
    created_unix: u64,
    game_root: String,
    files: Vec<BaselineFile>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BaselineDiff
{
    pub(crate) created_unix: u64,
    pub(crate) baseline_files: usize,
    pub(crate) unchanged: usize,
    pub(crate) changed: Vec<String>,
    pub(crate) missing: Vec<String>,
}

impl BaselineDiff
{
    pub(crate) fn is_clean(&self) -> bool
    {
        return self.changed.is_empty() && self.missing.is_empty();
    }
}

/// Capture the current vanilla files. Returns the path and count.
pub(crate) fn create_baseline(game_root: &Path) -> Result<(PathBuf, usize), AppError>
{
    ensure_state(game_root)?;
    ensure_no_mods_in_place(game_root, "taking a baseline")?;
    before_game_state_write(game_root, "baseline", StateWriteKind::Destructive)?;
    let mut files = Vec::new();
    for path in baseline_paths(game_root)?
    {
        let metadata = fs::metadata(&path)?;
        let relative = path
            .strip_prefix(game_root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        let mtime_unix = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        files.push(BaselineFile {
            path: relative,
            size: metadata.len(),
            mtime_unix,
            sha256: cached_content_hash(game_root, &path)?,
        });
    }
    let document = BaselineDocument {
        version: 1,
        created_unix: unix_now(),
        game_root: game_root.display().to_string(),
        files,
    };
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize baseline: {err}")))?;
    let path = baseline_path(game_root);
    write_text_atomic(&path, &format!("{text}\n"))?;
    if let Err(err) = flush_hash_cache(game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    return Ok((path, document.files.len()));
}

/// Tracked vanilla files: executable, core data/config, IMG archives and GXT
/// text. Mods that intentionally change these should prompt a new baseline.
fn baseline_paths(game_root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let mut paths = Vec::new();
    for name in crate::game::GameContext::resolve(game_root).bootstrap_executable_names()
    {
        let path = game_root.join(name);
        if path.is_file()
        {
            paths.push(path);
        }
    }
    let data = game_root.join("data");
    if data.is_dir()
    {
        for file in collect_files_recursive(&data)?
        {
            let extension = file
                .extension()
                .and_then(OsStr::to_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(extension.as_str(), "cfg" | "dat" | "ide" | "ipl" | "zon")
            {
                paths.push(file);
            }
        }
    }
    let models = game_root.join("models");
    if models.is_dir()
    {
        for file in collect_files_recursive(&models)?
        {
            if file
                .extension()
                .and_then(OsStr::to_str)
                .map(|extension| extension.eq_ignore_ascii_case("img"))
                .unwrap_or(false)
            {
                paths.push(file);
            }
        }
    }
    let text = game_root.join("text");
    if text.is_dir()
    {
        for file in collect_files_recursive(&text)?
        {
            if file
                .extension()
                .and_then(OsStr::to_str)
                .map(|extension| extension.eq_ignore_ascii_case("gxt"))
                .unwrap_or(false)
            {
                paths.push(file);
            }
        }
    }
    paths.sort();
    paths.dedup();
    return Ok(paths);
}

/// Refuse `action` while a run not cleaned up yet, or an install interrupted
/// half way, has its files in the game folder. A baseline would record them as
/// vanilla, the reference a clean diff is judged by; adopt would register them
/// as the user's own installed mods, which the run's cleanup then deletes.
pub(crate) fn ensure_no_mods_in_place(game_root: &Path, action: &str) -> Result<(), AppError>
{
    let applied = super::gc::applied_runs(game_root);
    if !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before {action}",
            applied.join(", ")
        )));
    }
    if let Some(interrupted) = crate::planning::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted; run `recover` before {action}",
            interrupted.txid
        )));
    }
    return Ok(());
}

/// Compare current files with the stored baseline. `None` when no baseline
/// exists yet.
pub(crate) fn diff_baseline(game_root: &Path) -> Result<Option<BaselineDiff>, AppError>
{
    let path = baseline_path(game_root);
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(None);
    };
    let document: BaselineDocument = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid baseline {}: {err}", path.display())))?;
    let mut diff = BaselineDiff {
        created_unix: document.created_unix,
        baseline_files: document.files.len(),
        unchanged: 0,
        changed: Vec::new(),
        missing: Vec::new(),
    };
    for file in &document.files
    {
        let live = game_root.join(&file.path);
        if !live.is_file()
        {
            diff.missing.push(file.path.clone());
            continue;
        }
        let hash = cached_content_hash(game_root, &live)?;
        if hash == file.sha256
        {
            diff.unchanged = diff.unchanged.saturating_add(1);
        }
        else
        {
            diff.changed.push(file.path.clone());
        }
    }
    if let Err(err) = flush_hash_cache(game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    return Ok(Some(diff));
}

fn baseline_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("baseline.json");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn baseline_detects_changed_and_missing_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-baseline-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write fixture");

        let (baseline, count) = create_baseline(&root).fixture("create baseline");
        assert!(baseline.is_file());
        assert_eq!(count, SAMPLE_COUNT);
        assert!(diff_baseline(&root).fixture("diff").fixture("baseline").is_clean());

        fs::write(root.join("data").join("handling.cfg"), b"modded").fixture("modify fixture");
        let diff = diff_baseline(&root).fixture("diff").fixture("baseline");
        assert_eq!(diff.changed, vec!["data/handling.cfg".to_string()]);

        fs::remove_file(root.join("gta_sa.exe")).fixture("remove fixture");
        let diff = diff_baseline(&root).fixture("diff").fixture("baseline");
        assert_eq!(diff.missing, vec!["gta_sa.exe".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_baseline_is_not_taken_while_a_run_is_still_applied()
    {
        // A baseline records the files on disk as vanilla, and a clean diff
        // against it is what lets a profile count as verified clean. Taken
        // while a prepared run's files were still in the game folder, it
        // recorded the modded files as vanilla.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-baseline-applied-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("data").join("handling.cfg"), b"modded by the run").fixture("write fixture");
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create fixture");
        let journal = journals.join("run-default-1.journal");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&root, "prepared", "default", &journal).fixture("record prepare");

        let refused = create_baseline(&root);

        assert!(refused.is_err(), "no baseline over an applied run");
        assert!(diff_baseline(&root).fixture("diff").is_none(), "nothing was recorded");
        crate::planning::record_deploy_event(&root, "rolled-back", "", &journal).fixture("record cleanup");
        create_baseline(&root).fixture("a baseline once the run is cleaned up");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
