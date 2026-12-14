//! The Health tab: doctor findings, dependency catalog, save sets and update status.

use super::{WIDE_FIELD_WIDTH, collect_local_packages, human_bytes, human_datetime, discover_install_at, collect_dependency_status, DependencyStatus, fetch_dependency, DependencyFetch, MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH, SaveSession, read_save_set_index, diff_save_revisions, SaveSetIndex, SaveSetDiff, nexus_api_key, UpdateCheckItem};

mod dashboard;
mod dependency_catalog;
mod save_sets;
mod update_status;


pub(super) const HEALTH_LIST_LIMIT: usize = 20;
