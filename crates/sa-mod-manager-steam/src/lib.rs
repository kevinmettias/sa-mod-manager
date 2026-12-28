//! What Steam keeps about a game on this computer, and the record of how it
//! changed. Everything here only reads Steam's files; nothing writes one, and
//! nothing goes over the network. No game is named: an app is its number.
//!
//! Steam's files are its own and change without notice. A part that is missing
//! or cannot be read leaves a [`Gap`](app::Gap) with the reason, and the rest is
//! told all the same.

pub mod achievements;
pub mod app;
pub mod catalog;
mod client_files;
pub mod days;
pub mod history;
pub mod install;
pub mod key_values;
mod library_cache;
mod licences;
pub mod online;
pub mod pictures;
pub mod played;
pub mod process_log;
pub mod sessions;
#[cfg(test)]
mod test_files;
pub mod vdf_tokens;
pub mod web_pages;
