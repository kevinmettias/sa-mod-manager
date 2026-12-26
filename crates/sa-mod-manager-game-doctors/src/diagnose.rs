//! The `diagnose` plugin operation: what a game's own doctor reads and answers.
//!
//! The host sends neutral facts about an install (its roots, variants, runtime
//! logs, infrastructure, dependencies, provider hints) and knows nothing about
//! the game. [`crate::games`] holds the doctor of each game.

pub(crate) mod facts;
pub(crate) mod files;
pub(crate) mod response;
pub(crate) mod san_andreas;
#[cfg(test)]
mod tests;

pub use self::response::findings_json;
