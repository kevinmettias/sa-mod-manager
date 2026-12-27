use crate::prelude::*;

pub(crate) struct InstallContext<'a>
{
    pub game_root: &'a Path,
    pub backup_root: &'a Path,
    pub journal: &'a mut fs::File,
    pub(crate) ledger: &'a crate::planning::DeploymentLedger,
}
