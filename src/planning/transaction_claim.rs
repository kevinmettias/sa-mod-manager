// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A transaction id reserved for one journaled change, with its journal path
/// and its own (freshly created, empty) backup directory.
pub(crate) struct ClaimedTransaction
{
    pub(crate) txid: String,
    pub(crate) journal_path: PathBuf,
    pub(crate) backup_root: PathBuf,
}

/// Upper bound on suffixes tried for one prefix and second.
const MAX_CLAIM_ATTEMPTS: u32 = 10_000;

/// Reserve a transaction id that no earlier transaction has used.
///
/// The id is `<prefix>-<unix seconds>`, with `-<n>` appended when that name is
/// taken. Seconds alone are not unique: two runs, installs or edits within one
/// second would share a journal (the second truncating the first) and a backup
/// directory (where "the first backup is the original" then skips the second
/// transaction's backup records). The backup directory is created with
/// `create_dir`, which fails when it exists, so the claim is atomic between
/// processes; a name whose journal or backup directory exists is never reused,
/// even one left orphaned by a crash or a partial cleanup.
pub(crate) fn claim_transaction(
    game_root: &Path,
    prefix: &str,
) -> Result<ClaimedTransaction, AppError>
{
    let state = state_directory(game_root);
    let journals = state.join("journals");
    let backups = state.join("backups");
    fs::create_dir_all(&journals)
        .with_context(|| format!("create journal directory {}", journals.display()))?;
    fs::create_dir_all(&backups)
        .with_context(|| format!("create backup directory {}", backups.display()))?;
    let seconds = unix_now();
    for attempt in 0..MAX_CLAIM_ATTEMPTS
    {
        let txid = if attempt == 0
        {
            format!("{prefix}-{seconds}")
        }
        else
        {
            format!("{prefix}-{seconds}-{attempt}")
        };
        let journal_path = journals.join(format!("{txid}.journal"));
        if journal_path.exists()
        {
            continue;
        }
        let backup_root = backups.join(&txid);
        match fs::create_dir(&backup_root)
        {
            Ok(()) => {
                return Ok(ClaimedTransaction {
                    txid,
                    journal_path,
                    backup_root,
                });
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::from(err)
                    .context(format!("create backup directory {}", backup_root.display())));
            }
        }
    }
    return Err(AppError::Tool(format!(
        "could not reserve a unique transaction id for `{prefix}` after {MAX_CLAIM_ATTEMPTS} attempts"
    )));
}

/// Create a claimed transaction's journal. It is created new: an existing
/// journal is an error, never truncated.
pub(crate) fn create_claimed_journal(journal_path: &Path) -> Result<fs::File, AppError>
{
    return fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(journal_path)
        .with_context(|| format!("create journal {}", journal_path.display()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn claims_are_unique_and_skip_orphaned_names()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-transaction-claim-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let first = claim_transaction(&root, "run-p").fixture("claim");
        let second = claim_transaction(&root, "run-p").fixture("claim again");
        assert_ne!(first.txid, second.txid);
        assert!(first.backup_root.is_dir() && second.backup_root.is_dir());

        // A journal whose backup directory was removed still blocks its name.
        create_claimed_journal(&first.journal_path).fixture("create journal");
        fs::remove_dir(&first.backup_root).fixture("remove backup directory");
        let third = claim_transaction(&root, "run-p").fixture("claim a third");
        assert_ne!(third.txid, first.txid);
        assert_ne!(third.txid, second.txid);

        assert!(
            create_claimed_journal(&first.journal_path).is_err(),
            "an existing journal is never truncated"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
