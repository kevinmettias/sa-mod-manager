use crate::prelude::*;

pub(crate) struct ApplyState
{
    pub txid: String,
    pub journal_path: PathBuf,
    pub backup_root: PathBuf,
}
