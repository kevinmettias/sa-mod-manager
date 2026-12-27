use crate::prelude::*;

#[derive(Clone, Serialize)]
pub struct ModInstallRootJson
{
    pub source: String,
    pub target: String,
    pub kind: String,
    pub enabled: bool,
    pub optional: bool,
}
