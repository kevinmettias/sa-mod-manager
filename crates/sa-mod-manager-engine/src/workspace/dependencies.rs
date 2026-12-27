use crate::prelude::*;

mod builtin_catalog;
mod user_catalog;
mod detection;
mod fetch;

pub(crate) use self::builtin_catalog::builtin_dependencies;
pub use self::user_catalog::{dependency_catalog, write_catalog_template};
pub use self::detection::collect_dependency_status;
pub(crate) use self::detection::collect_dependency_status_with;
pub use self::fetch::{DependencyFetch, fetch_dependency};

/// A dependency in the catalog: detection rules plus optional fetch source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Dependency
{
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub required_by: Vec<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DependencyStatus
{
    pub id: String,
    pub name: String,
    pub found: bool,
    pub optional: bool,
    pub required_by: Vec<String>,
    pub evidence: Vec<String>,
    pub has_source: bool,
    pub notes: String,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod other_game_tests;
