use crate::prelude::*;

pub(crate) struct InstallPlan
{
    pub(crate) package_id: String,
    pub(crate) package: PathBuf,
    pub(crate) game_root: PathBuf,
    pub(crate) profile: String,
    pub(crate) operations: Vec<InstallOperation>,
    pub(crate) skipped_options: Vec<String>,
    /// The option sources the plan was built with, persisted so a later
    /// re-analysis reproduces the same roots without re-passing `--include`.
    pub(crate) included_options: Vec<String>,
    pub(crate) warnings: Vec<String>,
}
