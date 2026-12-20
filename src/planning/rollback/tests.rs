use crate::prelude::FixtureValue;

mod backup_restoration;
mod new_file_removal;
mod case_variants;
mod preflight_refusals;
mod damaged_records;
mod interrupted_transactions;
mod kept_modloader_ini;
mod already_rolled_back;
mod moved_game_folder;
mod read_only_files;

use super::super::copy_journal::file_hash;
use crate::prelude::*;

fn new_line(dest: &Path) -> String
{
    return format!("new={}", escape_value(&dest.display().to_string()));
}

fn backup_line(dest: &Path, backup: &Path) -> String
{
    return format!(
        "backup={}|{}|{}",
        escape_value(&dest.display().to_string()),
        escape_value(&backup.display().to_string()),
        file_hash(backup).fixture("the test fixture is created before this assertion reads it")
    );
}

fn copy_line(source: &Path, dest: &Path) -> String
{
    return format!(
        "copy={}|{}|{}",
        escape_value(&source.display().to_string()),
        escape_value(&dest.display().to_string()),
        file_hash(dest).fixture("the test fixture is created before this assertion reads it")
    );
}

fn write_journal(path: &Path, lines: &[String])
{
    let mut text = "version=1\nmode=ephemeral-run\n".to_string();
    for line in lines
    {
        text.push_str(line);
        text.push('\n');
    }
    write_file(path, &text);
}

fn write_file(path: &Path, text: &str)
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
    }
    fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
}

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(root.join(".sa-mod-manager").join("journals")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(root.join(".sa-mod-manager").join("backups")).fixture("the test fixture is created before this assertion reads it");
    return root;
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
