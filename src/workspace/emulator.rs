//! A launchable integration for an external emulator whose state the manager
//! has validated.
//!
//! The manager does not emulate a console. It starts a registered emulator with
//! a validated state path when the registration supplies a `{state}` argument,
//! and always records the state identity and launch as experiment evidence.
//! PCSX2 `.p2s` is the first validated state format.
include!("emulator_parts/part_01.rs");
include!("emulator_parts/part_02.rs");
