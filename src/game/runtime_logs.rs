//! The loader and script-hook logs each game writes, whose tails explain a failed run.

#[cfg(test)]
use super::GameAdapterId;

/// A runtime log whose tail helps explain a failed run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeLogFile
{
    pub(crate) path: &'static str,
    pub(crate) lines: usize,
}

pub(super) const GTA_IV: [RuntimeLogFile; 3] = [
    RuntimeLogFile {
        path: "ScriptHook.log",
        lines: 30,
    },
    RuntimeLogFile {
        path: "ScriptHookDotNet.log",
        lines: 30,
    },
    RuntimeLogFile {
        path: "asiloader.log",
        lines: 30,
    },
];

pub(super) const GTA_V: [RuntimeLogFile; 2] = [
    RuntimeLogFile {
        path: "ScriptHookV.log",
        lines: 30,
    },
    RuntimeLogFile {
        path: "ScriptHookVDotNet.log",
        lines: 30,
    },
];

pub(super) const SA: [RuntimeLogFile; 4] = [
    RuntimeLogFile {
        path: "modloader/modloader.log",
        lines: 30,
    },
    RuntimeLogFile {
        path: "cleo.log",
        lines: 20,
    },
    RuntimeLogFile {
        path: "CrashInfo.log",
        lines: 30,
    },
    RuntimeLogFile {
        path: "crashinfo.log",
        lines: 30,
    },
];

/// Runtime-log strategy: the loader/script-hook logs a failed run writes,
/// with how many tail lines the doctor keeps. Saints Row has no dedicated
/// runtime tail and no longer inherits San Andreas's log names.
impl GameAdapterId
{
    pub(crate) fn runtime_log_files(self) -> &'static [RuntimeLogFile]
    {
        return match self
        {
            GameAdapterId::GtaIv => &GTA_IV,
            GameAdapterId::GtaV => &GTA_V,
            GameAdapterId::GtaSa => &SA,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }
}
