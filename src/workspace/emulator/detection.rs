//! Read-only discovery of installed emulators from environment variables and common install paths.

use super::{Serialize, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EmulatorCandidate
{
    pub(crate) core_id: String,
    pub(crate) executable: String,
    pub(crate) source: String,
}

/// Common installed-emulator locations. Detection is read-only and never
/// launches anything.
pub(crate) fn detect_emulators() -> Vec<EmulatorCandidate>
{
    let mut candidates = Vec::new();
    for (env, core) in [
        ("PCSX2_PATH", "pcsx2"),
        ("DOLPHIN_PATH", "dolphin"),
        ("RETROARCH_PATH", "retroarch"),
    ]
    {
        if let Some(value) = std::env::var_os(env)
        {
            let path = PathBuf::from(value);
            if path.is_file()
            {
                candidates.push(EmulatorCandidate {
                    core_id: core.to_string(),
                    executable: path.display().to_string(),
                    source: format!("${env}"),
                });
            }
        }
    }
    let mut roots = Vec::new();
    for variable in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"]
    {
        if let Some(value) = std::env::var_os(variable)
        {
            roots.push(PathBuf::from(value));
        }
    }
    for root in roots
    {
        for (relative, core) in [
            (r"Programs\PCSX2\pcsx2-qt.exe", "pcsx2"),
            (r"Programs\PCSX2\pcsx2.exe", "pcsx2"),
            (r"PCSX2\pcsx2-qt.exe", "pcsx2"),
            (r"Dolphin\Dolphin.exe", "dolphin"),
            (r"RetroArch\retroarch.exe", "retroarch"),
        ]
        {
            let path = root.join(relative);
            if path.is_file()
            {
                candidates.push(EmulatorCandidate {
                    core_id: core.to_string(),
                    executable: path.display().to_string(),
                    source: "common install path".to_string(),
                });
            }
        }
    }
    candidates.sort_by(|left, right| {
        left.core_id
            .cmp(&right.core_id)
            .then_with(|| left.executable.cmp(&right.executable))
    });
    candidates.dedup_by(|left, right| left.executable.eq_ignore_ascii_case(&right.executable));
    return candidates;
}
