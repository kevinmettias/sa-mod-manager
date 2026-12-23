//! Package-declared executable plugin validation of a proposed deployment plan
//! before a run or environment build writes anything.

use crate::prelude::*;
use crate::capabilities::package_store::ExternalPluginSpec;

/// Let package-declared executable plugins validate the deployment plan a run
/// or environment build proposes. The plugin receives the same plan JSON the
/// preview reports, plus per-file placements, and must return
/// `{"accepted": bool, "reason"?: string}`.
pub(crate) fn validate_deployment_plan(
    game_root: &Path,
    profile_name: &str,
    include_runtime: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_deployment_plan_with_plugins(
        &spec.plugins,
        game_root,
        profile_name,
        include_runtime,
    );
}

pub(super) fn validate_deployment_plan_with_plugins(
    plugins: &[ExternalPluginSpec],
    game_root: &Path,
    profile_name: &str,
    include_runtime: bool,
) -> Result<(), AppError>
{
    if !plugins.iter().any(validates_deployment_plan_plugin)
    {
        return Ok(());
    }
    let plan = collect_run_plan_with_identity(
        game_root,
        profile_name,
        PlanDetail {
            check_identical: false,
            include_runtime,
        },
    )?;
    let plan_value = deployment_plan_payload(&plan)?;
    for plugin in plugins.iter().filter(|plugin| validates_deployment_plan_plugin(plugin))
    {
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateDeploymentPlan.id(),
            &serde_json::json!({ "plan": &plan_value }),
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid deployment plan verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the deployment plan: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

fn validates_deployment_plan_plugin(plugin: &ExternalPluginSpec) -> bool
{
    return plugin.declares_operation(crate::capabilities::PluginOperation::ValidateDeploymentPlan);
}

/// The serialized plan a plugin inspects: the preview fields plus the per-file
/// source and destination placements that a run would apply.
fn deployment_plan_payload(plan: &RunPlan) -> Result<serde_json::Value, AppError>
{
    let mut value = serde_json::to_value(plan)
        .map_err(|err| AppError::Tool(format!("serialize deployment plan: {err}")))?;
    let placements: Vec<serde_json::Value> = plan
        .placements
        .iter()
        .map(|placement| {
            serde_json::json!({
                "mod_id": placement.mod_id,
                "source": placement.source.display().to_string(),
                "destination": placement.destination.display().to_string(),
            })
        })
        .collect();
    let in_place: Vec<String> = plan
        .in_place
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let Some(object) = value.as_object_mut() else
    {
        return Err(AppError::Tool(
            "serialized deployment plan is not an object".to_string(),
        ));
    };
    object.insert("placements".to_string(), serde_json::Value::Array(placements));
    object.insert("in_place".to_string(), serde_json::json!(in_place));
    return Ok(value);
}
