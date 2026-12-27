use crate::prelude::*;

pub struct InstallOperation
{
    pub source_root: String,
    pub(crate) target_kind: TargetKind,
    pub(crate) target_root: PathBuf,
    pub file_count: usize,
    pub total_bytes: u64,
    pub notes: Vec<String>,
    pub optional: bool,
}
