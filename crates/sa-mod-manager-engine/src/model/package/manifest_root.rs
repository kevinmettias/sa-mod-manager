use crate::prelude::*;

pub struct ManifestInstallRoot
{
    pub source: String,
    pub target: String,
    pub kind: TargetKind,
    pub optional: bool,
    pub enabled: bool,
    pub notes: Vec<String>,
}
