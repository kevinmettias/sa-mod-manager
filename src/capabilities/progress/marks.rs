//! Manual marks for items a save does not record; stored apart from
//! save-derived state, in the manager's folder of the game, and applied only
//! when the save leaves an item unknown.

use crate::prelude::*;

const MARKS_FILE: &str = "checklist-marks.json";

/// Hand marks keyed by category id and item id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ManualMarks
{
    entries: BTreeMap<String, bool>,
}

impl ManualMarks
{
    /// The marks kept for one game; none when no item was marked yet.
    pub(crate) fn load(game_root: &Path) -> Result<Self, AppError>
    {
        let path = marks_path(game_root);
        let text = match fs::read_to_string(&path)
        {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(AppError::Tool(format!("read {}: {err}", path.display()))),
        };
        return serde_json::from_str(&text)
            .map_err(|err| return AppError::Tool(format!("read {}: {err}", path.display())));
    }

    pub(crate) fn store(&self, game_root: &Path) -> Result<(), AppError>
    {
        let path = marks_path(game_root);
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| return AppError::Tool(format!("write {}: {err}", path.display())))?;
        return write_bytes_atomic(&path, text.as_bytes());
    }

    pub(crate) fn is_empty(&self) -> bool
    {
        return self.entries.is_empty();
    }

    pub(crate) fn mark(&mut self, category: &str, item: &str, done: bool)
    {
        let key = mark_key(category, item);
        self.entries.insert(key, done);
    }

    pub(crate) fn get(&self, category: &str, item: &str) -> Option<bool>
    {
        let key = mark_key(category, item);
        return self.entries.get(&key).copied();
    }
}

fn marks_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join(MARKS_FILE);
}

fn mark_key(category: &str, item: &str) -> String
{
    return format!("{category}/{item}");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn marks_come_back_and_a_damaged_file_is_reported()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-checklist-marks-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create the game folder");
        assert_eq!(ManualMarks::load(&root).expect("no file yet"), ManualMarks::default());

        let mut marks = ManualMarks::default();
        marks.mark("bridges", "bridge-01", true);
        marks.mark("bridges", "bridge-02", false);
        marks.store(&root).expect("store the marks");
        assert_eq!(ManualMarks::load(&root).expect("read them again"), marks);

        fs::write(marks_path(&root), "{").expect("damage the file");
        let error = ManualMarks::load(&root).expect_err("a damaged file is no empty list");
        assert!(error.to_string().contains(MARKS_FILE), "{error}");
        fs::remove_dir_all(&root).expect("remove the game folder");
    }
}
