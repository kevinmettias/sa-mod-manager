use crate::prelude::*;

pub(crate) struct InstallApplyState
{
    pub txid: String,
    pub journal_path: PathBuf,
    pub backup_root: PathBuf,
    pub(crate) staging_root: PathBuf,
}
