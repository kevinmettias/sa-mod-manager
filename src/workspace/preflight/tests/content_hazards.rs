//! Tests for the catalog finding line that names the matched mods and the fix.

use crate::workspace::compat::{CompatFinding, CompatFix};

#[test]
fn a_compat_blocker_names_the_mods_and_the_fix_command()
{
    use super::super::content_hazards::compat_finding_line;
    let finding = CompatFinding {
        rule: "immersive-weapons-rosa-weapon-dat".to_string(),
        kind: crate::model::CompatRuleKind::IgnoreFile,
        severity: crate::model::Severity::Error,
        message: "Immersive Weapons requires RoSA's weapon.dat to be ignored.".to_string(),
        evidence: vec!["enabled: immersive_weapons_pack-1, rosa_evolved_june".to_string()],
        fix: Some(CompatFix {
            kind: crate::model::CompatRuleFixKind::IgnoreFile,
            file: Some("weapon.dat".to_string()),
            above: None,
            below: None,
        }),
    };
    let line = compat_finding_line(&finding, "stress-test");
    assert!(
        line.contains("immersive_weapons_pack-1, rosa_evolved_june"),
        "the blocker names the matched mods: {line}"
    );
    assert!(
        line.contains("profile-ignore stress-test weapon.dat"),
        "the blocker names the command that clears it: {line}"
    );

    let conflict = CompatFinding {
        rule: "storyline-proper-fixes".to_string(),
        kind: crate::model::CompatRuleKind::Conflict,
        severity: crate::model::Severity::Error,
        message: "Storyline Improvement and Proper Fixes both replace the mission script; do not enable both.".to_string(),
        evidence: vec![
            "enabled: proper_fixes_for_rosa_evolved, storyline_improvement-2952".to_string(),
        ],
        fix: None,
    };
    let line = compat_finding_line(&conflict, "stress-test");
    assert!(
        line.contains("profile-disable stress-test <id>"),
        "a conflict names the command that resolves it: {line}"
    );
}
