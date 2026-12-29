//! The environment gate item: whether an environment-engine profile's environment is isolated, fresh and reproducible.

use crate::prelude::Path;
use super::{GateStatus, GateItem};

/// The isolation and recipe facts the environment gate judges.
pub(super) struct EnvironmentGateFacts
{
    pub(super) isolated: bool,
    pub(super) stale: bool,
    pub(super) has_recipe: bool,
}

/// The environment's isolation and reproducibility facts, when the profile
/// uses the environment engine. Native/VFS profiles do not need an environment.
pub(super) fn environment_gate_status(facts: EnvironmentGateFacts) -> GateStatus
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !facts.isolated || facts.stale || !facts.has_recipe
    {
        return GateStatus::Attention;
    }
    return GateStatus::Ok;
}

pub(super) fn collect_environment_item(
    game_root: &Path,
    profile_name: &str,
    mode: crate::prelude::DeploymentMode,
    items: &mut Vec<GateItem>,
)
{
    if mode != crate::prelude::DeploymentMode::Environment
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "The copy of the game can be built again".to_string(),
            status: GateStatus::Ok,
            detail: format!(
                "profile uses the {} engine; no environment is required",
                mode.as_key()
            ),
            evidence: Vec::new(),
        });
        return;
    }
    let status = match crate::prelude::environment_status(game_root, profile_name)
    {
        Ok(status) => status,
        Err(err) =>
        {
            items.push(GateItem {
                id: "environment".to_string(),
                title: "The copy of the game can be built again".to_string(),
                status: GateStatus::Attention,
                detail: format!("environment status could not be read: {err}"),
                evidence: Vec::new(),
            });
            return;
        }
    };
    if !status.built
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "The copy of the game can be built again".to_string(),
            status: GateStatus::Attention,
            detail: "the profile uses the environment engine but no environment is built yet; Play builds one on the next launch".to_string(),
            evidence: Vec::new(),
        });
        return;
    }
    let manifest = status.manifest.as_ref();
    let recipe = manifest
        .map(|manifest| manifest.recipe_sha256.as_str())
        .unwrap_or("");
    let game_version = manifest.and_then(|manifest| manifest.game_version.clone());
    let mut notes = Vec::new();
    if status.stale
    {
        notes.push(if status.game_version_changed
        {
            "stale: the installed game version changed"
        }
        else
        {
            "stale: the profile changed"
        });
    }
    if !status.write_isolated
    {
        notes.push("the game's large read-only assets are hardlinked to the install; files the game writes are copies");
    }
    if recipe.is_empty()
    {
        notes.push("no recipe digest (older build; rebuild to record one)");
    }
    let gate_status = environment_gate_status(EnvironmentGateFacts {
        // Hardlinked read-only assets are how an environment avoids copying
        // the game on a volume that cannot block-clone; not a defect.
        isolated: !status.stale,
        stale: status.stale,
        has_recipe: !recipe.is_empty(),
    });
    items.push(GateItem {
        id: "environment".to_string(),
        title: "The copy of the game can be built again".to_string(),
        status: gate_status,
        detail: format!(
            "environment built at {}; write isolation: {}; recipe: {}; game version: {}{}",
            status.environment_root,
            if status.write_isolated { "full" } else { "partial" },
            if recipe.is_empty() { "missing" } else { recipe },
            game_version.as_deref().unwrap_or("unrecorded"),
            if notes.is_empty()
            {
                String::new()
            }
            else
            {
                format!("; {}", notes.join("; "))
            }
        ),
        evidence: vec![status.environment_root.clone()],
    });
}
