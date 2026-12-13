//! Capture-provider contracts for save history.
//!
//! A save revision records *what produced it* and which state it represents.
//! File captures are the implemented provider; runtime, emulator, Input Lab and
//! XVPE artifacts are already importable and must declare the same capabilities
//! so consumers do not mistake transient or guest state for a plain save file.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct CaptureProviderDescriptor
{
    pub(crate) kind: &'static str,
    pub(crate) display: &'static str,
    /// The artifact represents persistent save files.
    pub(crate) file_state: bool,
    /// The artifact includes transient in-game state.
    pub(crate) transient_state: bool,
    /// The artifact includes guest machine/execution state.
    pub(crate) machine_state: bool,
    /// The manager can restore this artifact into a live game.
    pub(crate) restore: bool,
    pub(crate) notes: &'static str,
}

const CAPTURE_PROVIDERS: &[CaptureProviderDescriptor] = &[
    CaptureProviderDescriptor {
        kind: "save-file",
        display: "Save files",
        file_state: true,
        transient_state: false,
        machine_state: false,
        restore: true,
        notes: "The manager's own live-capture/restore of save roots.",
    },
    CaptureProviderDescriptor {
        kind: "runtime",
        display: "Runtime checkpoint",
        file_state: true,
        transient_state: true,
        machine_state: false,
        restore: true,
        notes: "Captured by game-specific runtime instrumentation; its save files restore like a file capture, but the capture hook is not built.",
    },
    CaptureProviderDescriptor {
        kind: "emulator",
        display: "Emulator save state",
        file_state: false,
        transient_state: true,
        machine_state: true,
        restore: false,
        notes: "Guest execution and machine state; import-only, not a save-file restore.",
    },
    CaptureProviderDescriptor {
        kind: "input-lab",
        display: "Recorded inputs",
        file_state: false,
        transient_state: true,
        machine_state: false,
        restore: false,
        notes: "Recorded inputs and timing for deterministic replay experiments.",
    },
    CaptureProviderDescriptor {
        kind: "xvpe",
        display: "XVPE simulation state",
        file_state: false,
        transient_state: true,
        machine_state: true,
        restore: false,
        notes: "Explicitly supported simulation state from a native XVPE runtime.",
    },
];

pub(crate) fn capture_provider_descriptors() -> &'static [CaptureProviderDescriptor]
{
    return CAPTURE_PROVIDERS;
}

pub(crate) fn capture_provider_descriptor(
    kind: &str,
) -> Option<&'static CaptureProviderDescriptor>
{
    let kind = kind.trim().to_ascii_lowercase();
    return CAPTURE_PROVIDERS
        .iter()
        .find(|provider| provider.kind == kind);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn providers_declare_what_state_they_represent()
    {
        let save = capture_provider_descriptor("save-file").fixture("save-file");
        assert!(save.file_state && save.restore && !save.machine_state);
        let runtime = capture_provider_descriptor("runtime").fixture("runtime");
        assert!(runtime.file_state && runtime.restore && runtime.transient_state);
        let emulator = capture_provider_descriptor("EMULATOR").fixture("emulator");
        assert!(emulator.machine_state && !emulator.file_state);
        assert!(!emulator.restore, "emulator state is not a save-file restore");
        assert!(capture_provider_descriptor("nope").is_none());
    }
}
