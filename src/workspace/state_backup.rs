//! Verified snapshots of manager control state.
//!
//! Large content keeps its existing recovery paths (run journals and
//! `backup-store`, trash, environments, update versions and save sessions).
//! This module protects the small authoritative files those paths assume are
//! intact: profiles, mod configs, active-profile, settings, registries and
//! metadata.
include!("state_backup_parts/part_01.rs");
include!("state_backup_parts/part_02.rs");
include!("state_backup_parts/part_03.rs");
