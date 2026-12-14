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
use crate::prelude::*;

mod file_layout;
mod status;
mod capture_request;
mod hook;
mod response_ingest;

use self::file_layout::{
    artifacts_root, bridge_path, request_path, requests_root, response_path, responses_root,
    runtime_root,
};
pub(crate) use self::status::{RuntimeBridgeManifest, runtime_bridge_status};
pub(crate) use self::capture_request::{
    RuntimeCaptureRequest, RuntimeCaptureSpec, read_runtime_request, request_runtime_capture,
};
pub(crate) use self::hook::{RuntimeHookConfig, run_runtime_hook};
pub(crate) use self::response_ingest::{RuntimeCaptureResponse, ingest_runtime_response};

const BRIDGE_VERSION: u32 = 1;
/// A heartbeat older than this means the hook is not running or is wedged.
pub(crate) const BRIDGE_STALE_SECS: u64 = 30;
const REQUIRED_CAPTURE_CAPABILITY: &str = "save-capture";

#[cfg(test)]
mod tests;
