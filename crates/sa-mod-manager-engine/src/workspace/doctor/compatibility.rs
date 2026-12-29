//! The compatibility modes that Windows runs the game in, which nobody sees who did not set them.

use super::{Finding, FindingDraft, Path, Severity};
use crate::game_launch::{CompatibilityMode, compatibility_modes};

/// Warn of a mode that Windows chose by itself, and name any other one.
pub(super) fn collect_compatibility_findings(game_root: &Path, runtime_root: &Path, findings: &mut Vec<Finding>)
{
    for mode in compatibility_modes(game_root, runtime_root)
    {
        finding_of(&mode).push(findings);
    }
}

fn finding_of(mode: &CompatibilityMode) -> FindingDraft
{
    let name = mode.program.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
    let modes = mode.modes.join(", ");
    let evidence = vec![format!("{}: {}", mode.program.display(), mode.entry)];
    if !mode.is_by_windows
    {
        return FindingDraft::new("system", "compatibility-mode-chosen", Severity::Info, &format!("{name} runs in a compatibility mode of Windows"))
            .detail(format!("{modes}: {}.", mode.who_set_it()))
            .fact("Compatibility mode", modes)
            .evidence(evidence);
    }
    let fix = if mode.is_for_everybody
    {
        "It holds for everybody who uses this computer, so only an administrator can take it away."
    }
    else
    {
        "`windows-mode clear` takes it away and keeps what stood there; `windows-mode restore` puts it back."
    };
    return FindingDraft::new("system", "compatibility-mode-by-windows", Severity::Warning, &format!("Windows put {name} into a compatibility mode by itself"))
        .detail(format!("Windows does so after a program crashed in a way that it knows, and does not say it: {modes}. A part of Windows then stands between the game and its graphics at every start. Together with an overlay, such as that of a store, the game can crash while it starts."))
        .evidence(evidence)
        .fix(fix);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_mode_that_windows_chose_is_a_warning_and_another_one_a_fact()
    {
        let mode = |is_by_windows: bool, is_for_everybody: bool| return CompatibilityMode { program: "F:/Games/Skylark.exe".into(), modes: vec!["One".to_string()], is_by_windows, is_for_everybody, entry: "$ One".to_string() };
        let told = |mode: &CompatibilityMode| {
            let mut findings = Vec::new();
            finding_of(mode).push(&mut findings);
            return findings.pop().expect("a finding");
        };
        let by_windows = told(&mode(true, false));
        assert_eq!(by_windows.severity, Severity::Warning);
        assert!(by_windows.title.contains("Skylark.exe") && by_windows.suggested_fix.as_ref().is_some_and(|fix| return fix.contains("windows-mode clear")));
        assert!(told(&mode(true, true)).suggested_fix.is_some_and(|fix| return fix.contains("administrator")));
        let by_hand = told(&mode(false, false));
        assert!(by_hand.severity == Severity::Info && by_hand.fact.is_some());
    }
}
