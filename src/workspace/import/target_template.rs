//! The package-relative folder each target kind installs into, resolved from
//! the loaded package's placement map.

use super::{Path, PlanPlacement, TargetKind};

pub(crate) fn target_template(kind: &TargetKind, package_id: &str, game_root: &Path) -> String
{
    let placement = PlanPlacement::resolve(game_root);
    return placement.destination_template(kind, package_id);
}
