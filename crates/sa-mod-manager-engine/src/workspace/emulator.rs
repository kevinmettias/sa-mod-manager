//! A launchable integration for an external emulator whose state the manager
//! has validated.
//!
//! The manager does not emulate a console. It starts a registered emulator with
//! a validated state path when the registration supplies a `{state}` argument,
//! and always records the state identity and launch as experiment evidence.
//! PCSX2 `.p2s` is the first validated state format.
use crate::prelude::*;

mod profile_store;
mod detection;
mod launch;

pub use self::profile_store::{read_emulator_profiles, register_emulator};
pub use self::detection::detect_emulators;
pub use self::launch::launch_emulator_state;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EmulatorProfile
{
    /// Stable id (`pcsx2`, `dolphin`, ...).
    pub id: String,
    /// Core/system id the state validator reports (`pcsx2`, `dolphin`, ...).
    pub core_id: String,
    pub executable: String,
    /// Arguments; `{state}`, `{state_name}` and `{state_dir}` are expanded.
    pub arguments: Vec<String>,
    pub notes: Vec<String>,
}

impl Default for EmulatorProfile
{
    fn default() -> Self
    {
        return Self {
            id: String::new(),
            core_id: String::new(),
            executable: String::new(),
            arguments: Vec::new(),
            notes: Vec::new(),
        };
    }
}

impl EmulatorProfile
{
    pub fn is_passing_state(&self) -> bool
    {
        return self
            .arguments
            .iter()
            .any(|argument| argument.contains("{state}"));
    }
}

#[cfg(test)]
mod tests;
