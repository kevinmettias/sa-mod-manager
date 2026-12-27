//! Throwaway game roots under the temp directory for tests that write mod.json files.

use super::*;

pub(super) fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root)
        .fixture("the test fixture is created before this assertion reads it");
    return root;
}

pub(super) fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
