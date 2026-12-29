//! The files that were opened as bytes last, to go on with one of them.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::{AppError, Path, PathBuf, fs, write_bytes_atomic};
use crate::settings::manager_config_directory;

const MOST_FILES: usize = 10;

fn place_of_list() -> Option<PathBuf>
{
    // Tests leave nothing in the person's own folder.
    return manager_config_directory().filter(|_| return are_the_persons_folders_in_use()).map(|folder| return folder.join("byte-files.json"));
}

/// The ones that are still there, the last one first. A list that cannot be read is no reason to complain.
#[must_use]
pub fn recent_files() -> Vec<PathBuf>
{
    let text = place_of_list().and_then(|list| return fs::read(list).ok()).unwrap_or_default();
    let files: Vec<PathBuf> = serde_json::from_slice(&text).unwrap_or_default();
    return files.into_iter().filter(|file| return file.is_file()).collect();
}

/// Note that a file was opened.
pub fn remember_opened(path: &Path) -> Result<(), AppError>
{
    let Some(list) = place_of_list() else
    {
        return Ok(());
    };
    let whole = std::path::absolute(path).unwrap_or_else(|_| return path.to_path_buf());
    let text = serde_json::to_vec_pretty(&with_first(recent_files(), whole)).map_err(|err| return AppError::Tool(format!("write the opened files: {err}")))?;
    return write_bytes_atomic(&list, &text);
}

fn with_first(files: Vec<PathBuf>, first: PathBuf) -> Vec<PathBuf>
{
    let is_other = |file: &PathBuf| return !file.to_string_lossy().eq_ignore_ascii_case(&first.to_string_lossy());
    let others: Vec<PathBuf> = files.into_iter().filter(is_other).take(MOST_FILES.saturating_sub(1)).collect();
    return std::iter::once(first).chain(others).collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn each_file_is_there_once_and_the_last_one_is_first()
    {
        let files = |names: &[&str]| return names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(with_first(files(&["a.sav", "b.sav", "c.sav"]), PathBuf::from("B.SAV")), files(&["B.SAV", "a.sav", "c.sav"]));
        let many: Vec<PathBuf> = (0..30).map(|number| return PathBuf::from(format!("{number}.sav"))).collect();
        assert_eq!(with_first(many, PathBuf::from("new.sav")).len(), MOST_FILES);
        assert!(remember_opened(Path::new("a.sav")).is_ok() && recent_files().is_empty(), "a test keeps nothing");
    }
}
