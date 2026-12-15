//! Preflight findings for dependencies a package declares in its own
//! machine-readable metadata (`depends`/`breaks` in Fabric or Forge formats).

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use super::preflight::PreflightOutcome;
use crate::prelude::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH, DeclaredRequirement, Path,
    collect_declared_requirements,
};

/// Package-declared dependencies (Fabric/Forge `depends`/`breaks`) are checked
/// for every adapter: an enabled mod whose mandatory requirement no imported
/// mod provides cannot work, and one whose provider is merely disabled is a
/// one-command fix.
pub(crate) fn push_declared_findings(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
)
{
    match collect_declared_requirements(game_root, profile_name)
    {
        Ok(requirements) =>
        {
            for requirement in &requirements
            {
                record_declared_finding(outcome, requirement);
            }
        }
        Err(err) => outcome.warnings.push(format!(
            "declared package dependencies could not be evaluated: {err}"
        )),
    }
}

fn record_declared_finding(outcome: &mut PreflightOutcome, requirement: &DeclaredRequirement)
{
    match requirement.status.as_str()
    {
        DECLARED_STATUS_MISSING =>
        {
            outcome.blockers.push(format!(
                "{} declares required dependency `{}` ({}), which no imported or enabled mod provides",
                requirement.dependent, requirement.dependency, requirement.evidence
            ));
        }
        DECLARED_STATUS_AVAILABLE =>
        {
            let provider = requirement.provider.as_deref().unwrap_or("an imported mod");
            outcome.warnings.push(format!(
                "{} declares required dependency `{}`, provided by imported mod `{provider}` but not enabled; run `deps --satisfy`",
                requirement.dependent, requirement.dependency
            ));
        }
        DECLARED_STATUS_CONFLICTING =>
        {
            let provider = requirement.provider.as_deref().unwrap_or("another mod");
            outcome.blockers.push(format!(
                "{} declares a conflict with `{}`, provided by enabled mod `{provider}` ({}); disable one of them",
                requirement.dependent, requirement.dependency, requirement.evidence
            ));
        }
        DECLARED_STATUS_VERSION_MISMATCH =>
        {
            if requirement.provider_enabled
            {
                outcome
                    .blockers
                    .push(version_mismatch_blocker(requirement));
            }
            else
            {
                outcome
                    .warnings
                    .push(idle_version_mismatch_warning(requirement));
            }
        }
        _ => {}
    }
}

fn version_mismatch_blocker(requirement: &DeclaredRequirement) -> String
{
    let provider = requirement.provider.as_deref().unwrap_or("an enabled mod");
    let required = requirement.version.as_deref().unwrap_or("a version");
    let supplied = requirement
        .provider_version
        .as_deref()
        .unwrap_or("an unknown version");
    return format!(
        "{} declares required dependency `{}` {required}, but enabled mod `{provider}` supplies {supplied}; update one of them or disable the dependent ({})",
        requirement.dependent, requirement.dependency, requirement.evidence
    );
}

/// The provider is imported but disabled, and its version would not satisfy the
/// requirement either. `deps --satisfy` will not enable it, so say why instead
/// of suggesting that command.
fn idle_version_mismatch_warning(requirement: &DeclaredRequirement) -> String
{
    let provider = requirement.provider.as_deref().unwrap_or("an imported mod");
    let required = requirement.version.as_deref().unwrap_or("a version");
    let supplied = requirement
        .provider_version
        .as_deref()
        .unwrap_or("an unknown version");
    return format!(
        "{} declares required dependency `{}` {required}; imported mod `{provider}` is disabled and supplies {supplied}, so enabling it would not satisfy the requirement",
        requirement.dependent, requirement.dependency
    );
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_version_mismatch_blocks_and_names_both_versions()
    {
        let mut outcome = PreflightOutcome::default();
        record_declared_finding(&mut outcome, &requirement_entry(DECLARED_STATUS_VERSION_MISMATCH));
        assert_eq!(outcome.blockers.len(), 1);
        let blocker = outcome.blockers.first().expect("one blocker");
        assert!(blocker.contains(">=2.0"), "{blocker}");
        assert!(blocker.contains("1.0.0"), "{blocker}");
        assert!(blocker.contains("`library`"), "{blocker}");
        assert!(outcome.warnings.is_empty());
    }

    #[test]
    fn a_disabled_mismatched_provider_warns_instead_of_blocking()
    {
        let mut idle = requirement_entry(DECLARED_STATUS_VERSION_MISMATCH);
        idle.provider_enabled = false;
        let mut outcome = PreflightOutcome::default();
        record_declared_finding(&mut outcome, &idle);
        assert!(outcome.blockers.is_empty());
        assert_eq!(outcome.warnings.len(), 1);
        let warning = outcome.warnings.first().expect("one warning");
        assert!(warning.contains("would not satisfy"));
        assert!(
            !warning.contains("deps --satisfy"),
            "the remedy is not a command that cannot help"
        );
    }

    fn requirement_entry(status: &str) -> DeclaredRequirement
    {
        return DeclaredRequirement {
            dependent: "app".to_string(),
            dependency: "librarymod".to_string(),
            version: Some(">=2.0".to_string()),
            kind: "requires".to_string(),
            mandatory: true,
            evidence: "fabric.mod.json".to_string(),
            provider: Some("library".to_string()),
            provider_version: Some("1.0.0".to_string()),
            provider_enabled: true,
            status: status.to_string(),
        };
    }
}
