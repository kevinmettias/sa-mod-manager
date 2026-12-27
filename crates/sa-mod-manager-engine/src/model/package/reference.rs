use crate::prelude::*;

#[derive(Clone)]
pub struct Reference
{
    pub path: PathBuf,
    pub kind: PackageKind,
    pub size: u64,
}
