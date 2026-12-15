//! The saved compose plan document: its format, reading it back into picks and writing picks out.

use crate::prelude::{
    AppError, MAX_CONTROL_FILE_BYTES,
    read_capped,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use super::ComposePick;

/// One pick as stored in a compose plan document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ComposePlanPick
{
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) take: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skip: Vec<String>,
}

/// A saved selection: replayable and shareable, so a curated texture pack is a
/// document rather than a series of ad-hoc commands.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ComposePlanFile
{
    #[serde(default = "compose_plan_version")]
    pub(crate) version: u32,
    pub(crate) picks: Vec<ComposePlanPick>,
}

pub(super) const COMPOSE_PLAN_VERSION: u32 = 1;

pub(super) fn compose_plan_version() -> u32
{
    return COMPOSE_PLAN_VERSION;
}

/// Read a compose plan document into picks.
pub(crate) fn read_compose_plan(path: &Path) -> Result<Vec<ComposePick>, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let plan: ComposePlanFile = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid compose plan {}: {err}", path.display()))
    })?;
    if plan.version > COMPOSE_PLAN_VERSION
    {
        return Err(AppError::Usage(format!(
            "compose plan {} is version {}, newer than this manager supports (max {COMPOSE_PLAN_VERSION})",
            path.display(),
            plan.version
        )));
    }
    let mut picks = Vec::new();
    for (index, pick) in plan.picks.into_iter().enumerate()
    {
        let plan_pick_to_compose_value = plan_pick_to_compose(index, pick);
        picks.push(plan_pick_to_compose_value?);
    }
    return Ok(picks);
}

pub(super) fn plan_pick_to_compose(index: usize, pick: ComposePlanPick) -> Result<ComposePick, AppError>
{
    return match (pick.take, pick.family)
    {
        (Some(pattern), None) => Ok(ComposePick {
            pattern,
            family: None,
            from: pick.from,
            skip: pick.skip,
        }),
        (None, Some(family)) => Ok(ComposePick {
            pattern: String::new(),
            family: Some(family),
            from: pick.from,
            skip: pick.skip,
        }),
        _ => Err(AppError::Usage(format!(
            "compose plan pick {} must have exactly one of `take` or `family`",
            index.saturating_add(1)
        ))),
    };
}

/// The plan document for a set of picks (what `--save-plan` writes).
pub(crate) fn compose_plan_document(picks: &[ComposePick]) -> serde_json::Value
{
    let entries: Vec<serde_json::Value> = picks
        .iter()
        .map(|pick| {
            let mut object = serde_json::Map::new();
            match &pick.family
            {
                Some(family) =>
                {
                    object.insert(
                        "family".to_string(),
                        serde_json::Value::String(family.clone()),
                    );
                }
                None =>
                {
                    object.insert(
                        "take".to_string(),
                        serde_json::Value::String(pick.pattern.clone()),
                    );
                }
            }
            if let Some(from) = &pick.from
            {
                object.insert("from".to_string(), serde_json::Value::String(from.clone()));
            }
            if !pick.skip.is_empty()
            {
                object.insert("skip".to_string(), serde_json::json!(pick.skip));
            }
            return serde_json::Value::Object(object);
        })
        .collect();
    let mut document = serde_json::Map::new();
    document.insert(
        "version".to_string(),
        serde_json::Value::from(COMPOSE_PLAN_VERSION),
    );
    document.insert("picks".to_string(), serde_json::Value::Array(entries));
    return serde_json::Value::Object(document);
}
