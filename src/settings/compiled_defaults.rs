//! Compiled-in default values and upper bounds for every configurable setting.


/// Confidence at or above which a readme copy instruction is auto-selected.
pub(super) const DEFAULT_README_AUTO_CONFIDENCE: f32 = 0.85;

/// Confidence at or above which a readme instruction is surfaced for review.
pub(super) const DEFAULT_README_REVIEW_CONFIDENCE: f32 = 0.60;

/// How often the UI re-checks pending ephemeral runs for cleanup.
pub(super) const DEFAULT_PENDING_RUN_WATCH_SECS: u64 = 2;

/// Load-order number prefixed to a mod's Mod Loader folder (`<prefix>_<mod>`).
pub(super) const DEFAULT_MODLOADER_ORDER_PREFIX: u32 = 100;

/// How many timestamped save snapshots to retain by default.
pub(super) const DEFAULT_SAVE_RETENTION: usize = 10;

/// Default automatic control-state snapshot cadence.
pub(super) const DEFAULT_STATE_BACKUP_MODE: &str = "every-write";

/// Default number of control-state snapshots retained per scope.
pub(super) const DEFAULT_STATE_BACKUP_KEEP: usize = 40;

/// A configured value is bounded to one week and a sane snapshot/trash count.
pub(super) const UPDATE_CHECK_MAX_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

pub(super) const MAX_STATE_BACKUP_KEEP: usize = 500;

pub(super) const MAX_ENVIRONMENT_TRASH_KEEP: usize = 20;
