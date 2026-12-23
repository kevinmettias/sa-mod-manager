//! The generic capability engines: package loading and, later, the save-layout,
//! raw-view, progress and world-map engines. They read package data and name no
//! game or adapter.

pub(crate) mod package_store;
pub(crate) mod plugin_operations;
pub(crate) mod progress;
pub(crate) mod raw_view;
pub(crate) mod save_layout;
pub(crate) mod world_map;

pub(crate) use self::plugin_operations::{PluginOperation, invoke_package_plugin};
pub(crate) use self::package_store::{
    PackageCatalogs, PackageOutcome, PackageRecord, PackageRoots, PackageShadow,
    PackageSourceKind, global_plugin_for_operation, global_strategy_plugin, load_packages,
    platform_package_roots,
};
pub(crate) use self::save_layout::{
    AnnotatedLayout, UsedPackage, parse_save_layout,
};
