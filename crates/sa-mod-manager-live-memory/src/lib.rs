//! The memory of a running program: finding a value in it, keeping the places that were
//! found in a table, changing and holding them, the way to a place that lasts over a
//! restart, and which instruction writes there.
//!
//! Nothing here decides which program may be opened or changed. That is the caller's
//! part, who knows what a game is and whether it is being played online.

pub mod code_changes;
pub mod follow;
pub mod hotkey;
pub mod listed;
pub mod place;
pub mod recording;
pub mod pointer_search;
pub mod scan;
pub mod script;
pub mod space;
pub mod speed;
pub mod structure;
pub mod table;
pub mod things;
pub mod ways;
#[cfg(any(test, feature = "test-support"))]
pub mod made_up;
#[cfg(windows)]
pub mod system;
#[cfg(not(windows))]
#[path = "no_system.rs"]
pub mod system;
