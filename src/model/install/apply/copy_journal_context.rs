use crate::prelude::*;

pub(crate) struct CopyJournalContext<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) backup_root: &'a Path,
    pub(crate) journal: &'a mut fs::File,
    pub(crate) deployment: crate::planning::DeploymentExecution,
    /// One for the whole transaction, however many contexts it uses.
    pub(crate) ledger: &'a crate::planning::DeploymentLedger,
}
