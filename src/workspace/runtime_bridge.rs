//! The game runtime bridge contract.
//!
//! A runtime hook is a separate process that can capture live in-game state the
//! manager cannot see by itself. This module defines the file protocol between
//! that hook and the manager: a heartbeat manifest, a request naming a staging
//! directory the manager controls, and a response that must name that exact
//! directory. The manager validates the process identity and heartbeat before
//! trusting a bridge, hashes the captured tree, and imports it as a runtime
//! revision; the hook never gets to name an arbitrary path the manager reads.
//!
//! This is the contract and its manager side. Shipping an actual in-game hook
//! remains a per-game integration.
include!("runtime_bridge_parts/part_01.rs");
include!("runtime_bridge_parts/part_02.rs");
include!("runtime_bridge_parts/part_03.rs");
