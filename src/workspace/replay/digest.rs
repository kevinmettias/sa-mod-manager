//! The trace's stable SHA-256 identity over its profile and canonical event lines.

use sha2::{Digest, Sha256};
use super::{ReplayEvent, canonical_event};

/// `sha256:` plus a 64-character hex digest.
pub(super) const SHA256_LABELED_HEX_BYTES: usize = 71;

pub(super) fn replay_digest(profile: &str, events: &[ReplayEvent]) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(b"sa-mod-manager replay v1\n");
    hasher.update(profile.as_bytes());
    hasher.update(b"\n");
    for event in events
    {
        hasher.update(canonical_event(event).as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
    hex.push_str("sha256:");
    for byte in digest
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}
