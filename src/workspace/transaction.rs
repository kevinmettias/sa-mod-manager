//! Shared recoverable-transaction primitives.
//!
//! This module is the first step of the consolidation described in
//! `docs/plans/transaction-engine.md`: process-aware resource locks, their
//! durable record format, and overlap checks. Save sessions are the first
//! consumer; update batches and the other journals follow without on-disk
//! schema changes.
include!("transaction_parts/part_01.rs");
include!("transaction_parts/part_02.rs");
