//! Runtimes a readme tells the user to install into the game folder first.

use super::{PackageEntry, line_payload, file_name};

/// The runtime a step into the game folder installs, when the step names one
/// as its object ("install Ultimate ASI Loader | into your game folder") and
/// the package does not ship it: a prerequisite, not a copy of the package.
pub(in crate::planning::analysis) fn runtime_step_requirement(line: &str, target: Option<&str>, entries: &[PackageEntry]) -> Option<&'static str>
{
    if target != Some(".")
    {
        return None;
    }
    let object = line_payload(line);
    let runtime = RUNTIME_STEPS
        .iter()
        .find(|runtime| runtime.names.iter().any(|name| object.contains(name)))?;
    let shipped = entries.iter().any(|entry| {
        let name = file_name(&entry.path);
        return !entry.is_dir && runtime.files.iter().any(|file| name.eq_ignore_ascii_case(file));
    });
    if shipped
    {
        return None;
    }
    return Some(runtime.label);
}

/// A runtime a readme may tell the user to install first: how a step names
/// it, and the files that ship it.
pub(in crate::planning::analysis) struct RuntimeStep
{
    pub(in crate::planning::analysis) label: &'static str,
    pub(in crate::planning::analysis) names: &'static [&'static str],
    pub(in crate::planning::analysis) files: &'static [&'static str],
}

pub(in crate::planning::analysis) const RUNTIME_STEPS: [RuntimeStep; 5] = [
    RuntimeStep {
        label: "ASI Loader",
        names: &["asi loader", "asiloader"],
        files: &["dinput8.dll", "vorbisFile.dll", "vorbisHooked.dll", "version.dll", "winmm.dll", "dsound.dll"],
    },
    RuntimeStep { label: "CLEO", names: &["cleo"], files: &["CLEO.asi"] },
    RuntimeStep { label: "Mod Loader", names: &["modloader", "mod loader"], files: &["modloader.asi"] },
    RuntimeStep { label: "SilentPatch", names: &["silentpatch", "silent patch"], files: &["SilentPatchSA.asi"] },
    RuntimeStep { label: "ScriptHook", names: &["scripthook", "script hook"], files: &["ScriptHookV.dll", "ScriptHook.dll"] },
];
