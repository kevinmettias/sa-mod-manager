use crate::prelude::*;

#[derive(Clone)]
pub struct CommandOptions
{
    pub game_root: PathBuf,
    pub profile: String,
    pub includes: BTreeSet<String>,
    pub excludes: BTreeSet<String>,
    pub write_manifest: bool,
}
