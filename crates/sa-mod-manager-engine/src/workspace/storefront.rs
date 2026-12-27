//! Package discovery over a local source directory.
//!
//! The update system answers "is an installed package newer?". This module
//! answers "what packages are available here?" for a folder of archives or
//! extracted packages, using the same analysis and refusals as import. It is a
//! provider-neutral starting point: a network provider can return the same
//! entries later without changing the review surface.
use crate::prelude::*;

mod local_source;
mod external_search;
mod release_resolution;
mod download;
mod acquisition;
mod catalog;

pub use self::local_source::{browse_package_source, install_storefront_package};
use self::external_search::SEARCH_TIMEOUT_SECS;
pub use self::external_search::{search_github_packages, search_nexus_packages};
pub(crate) use self::external_search::ExternalPackageEntry;
pub use self::release_resolution::{resolve_github_package, resolve_nexus_package};
pub(crate) use self::release_resolution::StorefrontAsset;
pub use self::download::{fetch_github_asset, fetch_nexus_asset};
pub(crate) use self::download::StorefrontFetchReport;
pub use self::acquisition::{GithubAcquire, NexusAcquire, acquire_github_package, acquire_nexus_package};
pub use self::catalog::{read_storefront_catalog, save_external_catalog};

#[cfg(test)]
mod tests;
