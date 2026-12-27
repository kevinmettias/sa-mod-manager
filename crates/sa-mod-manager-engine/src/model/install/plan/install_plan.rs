use crate::prelude::*;

pub struct InstallPlan
{
    pub package_id: String,
    pub package: PathBuf,
    pub game_root: PathBuf,
    pub profile: String,
    pub operations: Vec<InstallOperation>,
    pub(crate) skipped_options: Vec<String>,
    /// The option sources the plan was built with, persisted so a later
    /// re-analysis reproduces the same roots without re-passing `--include`.
    pub included_options: Vec<String>,
    pub warnings: Vec<String>,
    /// What the user's own option choices (`--include`, `--exclude`, or the
    /// choice stored on the mod) did not do: an option that names nothing in
    /// the package, an exclude inside a root that installs whole. An import
    /// prints these; the other warnings are context a preview shows.
    pub(crate) selection_warnings: Vec<String>,
}
