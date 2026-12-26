//! Shared recoverable-transaction primitives.
//!
//! This module is the first step of the consolidation described in
//! `docs/plans/transaction-engine.md`: process-aware resource locks, their
//! durable record format, and overlap checks. Save sessions are the first
//! consumer; update batches and the other journals follow without on-disk
//! schema changes.
use crate::prelude::*;

mod journal;
mod lock_publication;
mod lock_record;
mod lock_staleness;
mod process_identity;
mod resource_overlap;

pub(crate) use self::journal::Journal;
pub(crate) use self::lock_publication::create_lock_file;
pub(crate) use self::lock_record::{LockRecord, lock_text, parse_lock};
pub(crate) use self::lock_staleness::is_lock_file_stale;
#[cfg(test)]
pub(crate) use self::lock_staleness::is_lock_stale;
pub(crate) use self::process_identity::{
    is_process_alive, is_process_alive_with_identity, process_start_ticks, try_terminate_process,
};
pub(crate) use self::resource_overlap::{LockHolder, has_resource_overlap, normalized_resource, overlapping_lock};

#[cfg(test)]
mod tests;
