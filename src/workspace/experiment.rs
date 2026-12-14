//! A portable record of one reproducible experiment environment.
//!
//! The record ties together what the manager already knows separately: the
//! profile's identity, the deployment engine and environment recipe, the bound
//! save set and its active revision (including runtime/emulator/input-lab
//! provenance), each mod's imported source identity, and the installed game
//! version. A digest over the canonical record makes two environments
//! comparable without shipping their files.
use super::content_identity::sha256_bytes;
include!("experiment_parts/part_01.rs");
include!("experiment_parts/part_02.rs");
include!("experiment_parts/part_03.rs");
include!("experiment_parts/part_04.rs");
