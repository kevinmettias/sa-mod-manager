// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

use super::copy_journal::{apply_generated_bytes_with_journal, sync_journal, write_journal_preamble};
use super::transaction_claim::{ClaimedTransaction, claim_transaction, create_claimed_journal};

/// Rewrite one game file (for example `modloader/modloader.ini`) through the
/// same journal/backup path as a run, so `cleanup-run <journal>` restores it.
/// The caller must hold the run lock: a managed launch holds it while the game
/// runs, and a file rewritten under a live run makes that run's rollback
/// refuse to restore anything, leaving the game folder modded.
pub(crate) struct GameFileRewrite<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) path: &'a Path,
    /// The file's new bytes, in the encoding the file is written in.
    pub(crate) content: &'a [u8],
    pub(crate) description: &'a str,
}

pub(crate) fn rewrite_game_file_journaled(
    _run_lock: &RunLock,
    rewrite: GameFileRewrite<'_>,
) -> Result<PathBuf, AppError>
{
    if !rewrite.path.starts_with(rewrite.game_root)
    {
        return Err(AppError::Usage(format!(
            "refusing to rewrite a file outside the game root: {}",
            rewrite.path.display()
        )));
    }
    // A run prepared without a launch stays applied after it releases the
    // lock; rewriting one of its files would make it the original here and
    // leave the run's cleanup refusing the change.
    // An unchanged file is left alone either way.
    let unchanged = fs::read(rewrite.path)
        .is_ok_and(|bytes| bytes == rewrite.content);
    let applied = super::deploy_history::applied_runs(rewrite.game_root);
    if !unchanged && !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before changing {}",
            applied.join(", "),
            rewrite.path.display()
        )));
    }
    ensure_state(rewrite.game_root)?;
    let ClaimedTransaction {
        txid,
        journal_path,
        backup_root,
    } = claim_transaction(
        rewrite.game_root,
        &format!("manual-{}", safe_name(rewrite.description)),
    )?;
    let mut journal = create_claimed_journal(&journal_path)?;
    write_journal_preamble(&mut journal, rewrite.game_root)?;
    writeln!(journal, "txid={}", escape_value(&txid))?;
    writeln!(journal, "mode=manual-edit")?;
    writeln!(journal, "description={}", escape_value(rewrite.description))?;
    writeln!(journal, "created_unix={}", unix_now())?;
    let mut copy_context = CopyJournalContext {
        game_root: rewrite.game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: crate::planning::DeploymentExecution::default(),
    };
    apply_generated_bytes_with_journal(rewrite.content, rewrite.path, &mut copy_context)?;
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
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        fs::write(&path, "Profile = Default\n").fixture("write fixture");

        let run_lock = crate::planning::acquire_run_lock(&root).fixture("lock");
        let journal =
            rewrite_game_file_journaled(
                &run_lock,
                GameFileRewrite {
                    game_root: &root,
                    path: &path,
                    content: b"Profile = SAMM_x\n",
                    description: "test-edit",
                },
            )
            .fixture("rewrite");
        assert_eq!(
            fs::read_to_string(&path).fixture("read"),
            "Profile = SAMM_x\n"
        );
        rollback_journal(&journal, &root).fixture("rollback");
        assert_eq!(
            fs::read_to_string(&path).fixture("read restored"),
            "Profile = Default\n"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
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
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        fs::write(&path, "original\n").fixture("write fixture");

        let run_lock = crate::planning::acquire_run_lock(&root).fixture("lock");
        let first = rewrite_test_game_file(&run_lock, &root, &path, "a\n").fixture("first edit");
        let second = rewrite_test_game_file(&run_lock, &root, &path, "a\n").fixture("repeat edit");
        let third = rewrite_test_game_file(&run_lock, &root, &path, "b\n").fixture("third edit");
        assert_ne!(first, second, "each edit has its own journal");
        assert_ne!(second, third, "each edit has its own journal");
        assert_ne!(first, third, "each edit has its own journal");

        rollback_journal(&third, &root).fixture("roll back the third edit");
        assert_eq!(fs::read_to_string(&path).fixture("read"), "a\n");
        rollback_journal(&second, &root).fixture("roll back the repeat edit");
        rollback_journal(&first, &root).fixture("roll back the first edit");
        assert_eq!(
            fs::read_to_string(&path).fixture("read restored"),
            "original\n",
            "the original survives edits made within one second"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_game_file_is_not_rewritten_over_a_prepared_run()
    {
        // `prepare-run` without `--launch` leaves its run applied with the run
        // lock released. A rewrite of modloader.ini (a ModLoader prune, applied
        // priorities) then backed up the run's ini as the original, and the
        // run's cleanup refused because its ini had changed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-manual-edit-prepared-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        fs::write(&path, "Profile = SAMM_default\n").fixture("the run's ini");
        ensure_state(&root).fixture("state");
        let journal = state_directory(&root).join("journals").join("run-default-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals")).fixture("create journals");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "default", &journal).fixture("record prepare");

        let run_lock = crate::planning::acquire_run_lock(&root).fixture("lock");
        let refused = rewrite_test_game_file(&run_lock, &root, &path, "Profile = Default\n");

        assert!(refused.is_err(), "the rewrite waits for the prepared run");
        assert_eq!(fs::read_to_string(&path).fixture("read"), "Profile = SAMM_default\n");
        rewrite_test_game_file(&run_lock, &root, &path, "Profile = SAMM_default\n")
            .fixture("a rewrite that changes nothing is not refused");
        drop(run_lock);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn rewrite_test_game_file(
        run_lock: &RunLock,
        root: &Path,
        path: &Path,
        content: &str,
    ) -> Result<PathBuf, AppError>
    {
        return rewrite_game_file_journaled(
            run_lock,
            GameFileRewrite {
                game_root: root,
                path,
                content: content.as_bytes(),
                description: "edit",
            },
        );
    }
}
