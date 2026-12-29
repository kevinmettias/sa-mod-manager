//! Game packages: finding, loading, checking and combining them, and the engines
//! over what they declare: saves, progress, maps, viewers and codecs. Nothing
//! here names a game, and nothing here changes a game folder.

pub mod adapter_codecs;
pub mod byte_tools;
pub mod component_matching;
pub mod declared_names;
pub mod installs;
pub mod memory_layout;
pub mod model;
pub mod package_store;
pub mod plugin_operations;
pub mod progress;
pub mod published_names;
pub mod raw_view;
pub mod save_layout;
pub mod save_matching;
pub mod save_sheet;
pub mod search_words;
pub mod strategies;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod vocabulary;
pub mod warnings;
pub mod world_map;

pub use self::plugin_operations::{PluginOperation, invoke_package_plugin};
pub use self::package_store::{
    PackageOutcome, PackageRecord, PackageRoots, PackageShadow,
    PackageSourceKind, PluginScope, load_packages,
    platform_package_roots, require_operation_plugin, resolve_operation_plugin,
    resolve_tool_plugin, operation_plugins,
};
pub use self::save_layout::{
    AnnotatedLayout, UsedPackage, parse_save_layout,
};
pub use self::save_matching::SaveName;
pub use self::save_matching::{SaveMatcher, SaveStrategyPlugin};

mod prelude
{
    pub(crate) use crate::model::*;
    #[cfg(test)]
    pub(crate) use crate::test_support::{ADAPTER_IV, ADAPTER_SA, ADAPTER_V};
    pub(crate) use crate::warnings::log_warn;
    pub(crate) use sa_mod_manager_foundation::app_error::{AppError, ErrorContext};
    pub(crate) use sa_mod_manager_foundation::atomic::write_bytes_atomic;
    pub(crate) use sa_mod_manager_foundation::state::{safe_name, state_directory};
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) use sa_mod_manager_foundation::test_support::FixtureValue;
    pub(crate) use serde::{Deserialize, Serialize};
    pub(crate) use std::collections::{BTreeMap, BTreeSet};
    pub(crate) use std::ffi::OsStr;
    pub(crate) use std::path::{Path, PathBuf};
    pub(crate) use std::time::{Duration, Instant, UNIX_EPOCH};
    #[cfg(test)]
    pub(crate) use std::time::SystemTime;
    pub(crate) use std::{env, fmt, fs};
}
