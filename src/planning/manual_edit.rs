use crate::prelude::*;

use super::copy_journal::{DIRECTORIES_JOURNALED, apply_generated_file_with_journal, sync_journal};
use super::transaction_claim::{ClaimedTransaction, claim_transaction, create_claimed_journal};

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
    let ClaimedTransaction {
        txid,
        journal_path,
        backup_root,
    } = claim_transaction(game_root, &format!("manual-{}", safe_name(description)))?;
    let mut journal = create_claimed_journal(&journal_path)?;
    writeln!(journal, "version=1")?;
    writeln!(journal, "{DIRECTORIES_JOURNALED}")?;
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

    #[test]
    fn edits_in_the_same_second_get_their_own_journals()
    {
        // A double-clicked Apply, or a script, can journal several edits
        // within one second. Each must keep its own journal and backups: a
        // shared transaction id truncated the first journal (losing the
        // original's backup record) and made later edits reuse its backups.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-manual-edit-same-second-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(path.parent().expect("parent")).expect("create fixture");
        fs::write(&path, "original\n").expect("write fixture");

        let first = rewrite_game_file_journaled(&root, &path, "a\n", "edit").expect("first edit");
        let second = rewrite_game_file_journaled(&root, &path, "a\n", "edit").expect("repeat edit");
        let third = rewrite_game_file_journaled(&root, &path, "b\n", "edit").expect("third edit");
        assert_ne!(first, second, "each edit has its own journal");
        assert_ne!(second, third, "each edit has its own journal");
        assert_ne!(first, third, "each edit has its own journal");

        rollback_journal(&third, &root).expect("roll back the third edit");
        assert_eq!(fs::read_to_string(&path).expect("read"), "a\n");
        rollback_journal(&second, &root).expect("roll back the repeat edit");
        rollback_journal(&first, &root).expect("roll back the first edit");
        assert_eq!(
            fs::read_to_string(&path).expect("read restored"),
            "original\n",
            "the original survives edits made within one second"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
