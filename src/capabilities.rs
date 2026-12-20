//! The generic capability engines: package loading and, later, the save-layout,
//! raw-view, progress and world-map engines. They read package data and name no
//! game or adapter.

pub(crate) mod package_store;
pub(crate) mod progress;
pub(crate) mod raw_view;
pub(crate) mod save_layout;
pub(crate) mod world_map;

pub(crate) use self::package_store::{
    PackageOutcome, PackageRecord, PackageRoots, PackageShadow, PackageSourceKind,
    compiled_img_archive_declared, compiled_save_codec_declared,
    compiled_save_recency_declared, compiled_special_k_local_declared, load_packages,
    platform_package_roots,
};
pub(crate) use self::save_layout::{
    AnnotatedLayout, UsedPackage, parse_save_layout,
};
