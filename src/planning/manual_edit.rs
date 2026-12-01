use crate::prelude::*;

use super::copy_journal::{apply_generated_file_with_journal, sync_journal};

/// Rewrite one game file (for example `modloader/modloader.ini`) through the
/// same journal/backup path as a run, so `cleanup-run <journal>` restores it.
pub(crate) fn rewrite_game_file_journaled(
    game_root: &Path,
    path: &Path,
    content: &str,
    description: &str,
) -> Result<PathBuf, AppError>
{
    if !path.starts_with(game_root)
    {
        return Err(AppError::Usage(format!(
            "refusing to rewrite a file outside the game root: {}",
            path.display()
        )));
    }
    ensure_state(game_root)?;
    let txid = format!("manual-{}-{}", safe_name(description), unix_now());
    let state = state_directory(game_root);
    let journal_path = state.join("journals").join(format!("{txid}.journal"));
    let backup_root = state.join("backups").join(&txid);
    fs::create_dir_all(&backup_root)?;
    let mut journal = fs::File::create(&journal_path)
        .with_context(|| format!("create journal {}", journal_path.display()))?;
    writeln!(journal, "version=1")?;
    writeln!(journal, "txid={}", escape_value(&txid))?;
    writeln!(journal, "mode=manual-edit")?;
    writeln!(journal, "description={}", escape_value(description))?;
    writeln!(journal, "created_unix={}", unix_now())?;
    let mut copy_context = CopyJournalContext {
        game_root,
        backup_root: &backup_root,
        journal: &mut journal,
    };
    apply_generated_file_with_journal(content, path, &mut copy_context)?;
    sync_journal(&mut journal)?;
    return Ok(journal_path);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::planning::rollback_journal;

    #[test]
    fn manual_edit_is_journaled_and_rolls_back()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-manual-edit-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(path.parent().expect("parent")).expect("create fixture");
        fs::write(&path, "Profile = Default\n").expect("write fixture");

        let journal =
            rewrite_game_file_journaled(&root, &path, "Profile = SAMM_x\n", "test-edit")
                .expect("rewrite");
        assert_eq!(
            fs::read_to_string(&path).expect("read"),
            "Profile = SAMM_x\n"
        );
        rollback_journal(&journal, &root).expect("rollback");
        assert_eq!(
            fs::read_to_string(&path).expect("read restored"),
            "Profile = Default\n"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
