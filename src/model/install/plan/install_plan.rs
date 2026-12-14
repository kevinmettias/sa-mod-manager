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
    /// What the user's own option choices (`--include`, `--exclude`, or the
    /// choice stored on the mod) did not do: an option that names nothing in
    /// the package, an exclude inside a root that installs whole. An import
    /// prints these; the other warnings are context a preview shows.
    pub(crate) selection_warnings: Vec<String>,
}
