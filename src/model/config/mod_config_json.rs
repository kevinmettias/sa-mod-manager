use crate::prelude::*;

#[derive(Clone)]
pub(crate) struct ModConfigJson
{
    pub(crate) id: String,
    pub(crate) package: PathBuf,
    pub(crate) source_root: Option<PathBuf>,
    pub(crate) enabled: bool,
    pub(crate) shape: Option<String>,
    pub(crate) review: Option<String>,
    pub(crate) requires: Vec<String>,
    pub(crate) conflicts: Vec<String>,
    pub(crate) install_roots: Vec<ModInstallRootJson>,
}
