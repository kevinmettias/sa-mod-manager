//! A deterministic consumer for canonical Input Lab / XVPE traces.
//!
//! The manager does not inject input into a game. It does turn a validated
//! `InputTrace` into an ordered replay stream a host or an external runner can
//! consume, and records the trace's identity so the execution can be attached
//! to an experiment. The same bytes always produce the same event order and a
//! stable digest.
include!("replay_parts/part_01.rs");
include!("replay_parts/part_02.rs");
