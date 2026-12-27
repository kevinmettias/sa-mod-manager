use crate::prelude::*;

pub(crate) struct CopyJournalContext<'a>
{
    pub game_root: &'a Path,
    pub backup_root: &'a Path,
    pub journal: &'a mut fs::File,
    pub deployment: crate::planning::DeploymentExecution,
    /// One for the whole transaction, however many contexts it uses.
    pub(crate) ledger: &'a crate::planning::DeploymentLedger,
}
