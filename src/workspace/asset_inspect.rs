//! Inspection and derived transformations of GTA SA IMG archives (`VER2`).
//!
//! The archive begins with the ASCII magic `VER2`, an entry count, then one
//! 32-byte directory entry per file: sector offset, streaming sectors, archive
//! sectors and a 24-byte name. Data is addressed in 2048-byte sectors.
//!
//! Transformations write a *derived* archive and never the source: entries are
//! re-addressed into a freshly laid-out data area, untouched data is copied
//! verbatim, the replacement payload is padded to whole sectors, and the result
//! is reopened and checked (directory, bounds, target bytes) before it is
//! reported.
include!("asset_inspect_parts/part_01.rs");
include!("asset_inspect_parts/part_02.rs");
include!("asset_inspect_parts/part_03.rs");
