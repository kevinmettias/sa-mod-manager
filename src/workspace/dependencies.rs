use crate::prelude::*;

mod builtin_catalog;
mod user_catalog;
mod detection;
mod fetch;

pub(crate) use self::builtin_catalog::builtin_dependencies;
pub(crate) use self::user_catalog::{dependency_catalog, write_catalog_template};
pub(crate) use self::detection::collect_dependency_status;
pub(crate) use self::fetch::{DependencyFetch, fetch_dependency};

/// A dependency in the catalog: detection rules plus optional fetch source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Dependency
{
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) files: Vec<String>,
    #[serde(default)]
    pub(crate) folders: Vec<String>,
    #[serde(default)]
    pub(crate) optional: bool,
    #[serde(default)]
    pub(crate) required_by: Vec<String>,
    #[serde(default)]
    pub(crate) url: Option<String>,
    #[serde(default)]
    pub(crate) sha256: Option<String>,
    #[serde(default)]
    pub(crate) notes: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DependencyStatus
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) found: bool,
    pub(crate) optional: bool,
    pub(crate) required_by: Vec<String>,
    pub(crate) evidence: Vec<String>,
    pub(crate) has_source: bool,
    pub(crate) notes: String,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod other_game_tests;
