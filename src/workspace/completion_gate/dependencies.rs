//! The dependency gate item: declared requirements that are missing, conflicting, version-mismatched or imported but disabled.

use crate::prelude::{
    AppError, Path,
    collect_declared_requirements,
};
use crate::prelude::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH,
};
use super::{GateItem, GateStatus, capped_evidence, EVIDENCE_LIMIT};

pub(super) fn collect_dependency_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let requirements = collect_declared_requirements(game_root, profile_name)?;
    let missing = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_MISSING)
        .count();
    let conflicting = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_CONFLICTING)
        .count();
    let mismatched_active = requirements
        .iter()
        .filter(|requirement| {
            requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                && requirement.provider_enabled
        })
        .count();
    // A disabled provider whose version is wrong is like an unusable imported
    // provider: worth attention, but enabling it would not help, and the run is
    // not blocked by a requirement it cannot satisfy anyway.
    let mismatched_idle = requirements
        .iter()
        .filter(|requirement| {
            requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                && !requirement.provider_enabled
        })
        .count();
    let mismatched = mismatched_active.saturating_add(mismatched_idle);
    let available = requirements
        .iter()
        .filter(|requirement| requirement.status == DECLARED_STATUS_AVAILABLE)
        .count();
    let unsatisfied = missing > 0 || conflicting > 0 || mismatched_active > 0;
    let imported_but_unusable = available > 0 || mismatched_idle > 0;
    let status = if unsatisfied
    {
        GateStatus::Blocked
    }
    else if imported_but_unusable
    {
        GateStatus::Attention
    }
    else
    {
        GateStatus::Ok
    };
    items.push(GateItem {
        id: "dependencies".to_string(),
        title: "Mandatory dependencies validated".to_string(),
        status,
        detail: format!(
            "{} declared; {missing} missing, {conflicting} conflicting, {mismatched} version-mismatched, {available} imported but disabled",
            requirements.len()
        ),
        evidence: capped_evidence(
            requirements
                .iter()
                .filter(|requirement| {
                    requirement.status == DECLARED_STATUS_MISSING
                        || requirement.status == DECLARED_STATUS_CONFLICTING
                        || requirement.status == DECLARED_STATUS_VERSION_MISMATCH
                })
                .map(|requirement| {
                    format!(
                        "{} {} `{}` ({})",
                        requirement.dependent,
                        requirement.kind,
                        requirement.dependency,
                        requirement.status
                    )
                })
                .collect(),
            EVIDENCE_LIMIT,
            "requirement(s); run `deps` for the full list",
        ),
    });
    return Ok(());
}
