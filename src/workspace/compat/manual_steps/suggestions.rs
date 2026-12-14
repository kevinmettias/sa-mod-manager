//! Suggests the load-order-latest provider for each undecided external-tool target and records the suggestions.

use super::{Serialize, Path, AppError, state_directory, read_profile_json, collect_manual_step_targets, ProfileJson, BTreeMap, load_profile_for_edit, write_profile_json};

/// One undecided shared external-tool target with the provider a file copy
/// would keep: the enabled mod latest in load order, the same rule file
/// conflicts use. The manager never applies these steps itself; a suggestion
/// only names what the recorded decision would be.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepSuggestion
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    pub(crate) suggested: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepSuggestionReport
{
    pub(crate) profile: String,
    /// Shared external-tool targets in the profile, decided or not.
    pub(crate) shared: usize,
    pub(crate) undecided: usize,
    pub(crate) suggestions: Vec<StepSuggestion>,
}

/// Every shared external-tool target still lacking a recorded decision, with
/// the load-order-latest provider suggested for each. Targets the user already
/// decided are left alone, so a partial decision set is never overwritten.
pub(crate) fn suggest_step_choices(
    game_root: &Path,
    profile_name: &str,
) -> Result<StepSuggestionReport, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let load_orders = profile_load_orders(&profile);
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let shared = report.targets.len();
    let mut suggestions = Vec::new();
    for target in report.targets
    {
        if target.chosen.is_some()
        {
            continue;
        }
        let Some(suggested) = latest_provider(&target.providers, &load_orders) else {
            continue;
        };
        suggestions.push(StepSuggestion {
            target: target.target,
            providers: target.providers,
            suggested,
        });
    }
    return Ok(StepSuggestionReport {
        profile: profile_name.to_string(),
        shared,
        undecided: suggestions.len(),
        suggestions,
    });
}

pub(in crate::workspace::compat) fn profile_load_orders(profile: &ProfileJson) -> BTreeMap<String, i32>
{
    return profile
        .mods
        .iter()
        .map(|entry| (entry.id.clone(), entry.load_order))
        .collect();
}

pub(in crate::workspace::compat) fn latest_provider(providers: &[String], load_orders: &BTreeMap<String, i32>) -> Option<String>
{
    return providers
        .iter()
        .max_by(|left, right| {
            let left_key = (load_orders.get(*left).copied().unwrap_or_default(), *left);
            let right_key = (
                load_orders.get(*right).copied().unwrap_or_default(),
                *right,
            );
            left_key.cmp(&right_key)
        })
        .cloned();
}

/// Record every suggested decision in one profile write and return how many
/// were recorded.
pub(crate) fn apply_step_suggestions(
    game_root: &Path,
    profile_name: &str,
    suggestions: &[StepSuggestion],
) -> Result<usize, AppError>
{
    if suggestions.is_empty()
    {
        return Ok(0);
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("step_choices".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile step_choices field is not an object".to_string(),
        ));
    };
    for suggestion in suggestions
    {
        object.insert(
            suggestion.target.clone(),
            serde_json::Value::String(suggestion.suggested.clone()),
        );
    }
    write_profile_json(game_root, &profile)?;
    return Ok(suggestions.len());
}
