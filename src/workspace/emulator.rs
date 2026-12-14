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

pub(crate) use self::profile_store::{read_emulator_profiles, register_emulator};
pub(crate) use self::detection::detect_emulators;
pub(crate) use self::launch::launch_emulator_state;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct EmulatorProfile
{
    /// Stable id (`pcsx2`, `dolphin`, ...).
    pub(crate) id: String,
    /// Core/system id the state validator reports (`pcsx2`, `dolphin`, ...).
    pub(crate) core_id: String,
    pub(crate) executable: String,
    /// Arguments; `{state}`, `{state_name}` and `{state_dir}` are expanded.
    pub(crate) arguments: Vec<String>,
    pub(crate) notes: Vec<String>,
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
    pub(crate) fn is_passing_state(&self) -> bool
    {
        return self
            .arguments
            .iter()
            .any(|argument| argument.contains("{state}"));
    }
}

#[cfg(test)]
mod tests;
