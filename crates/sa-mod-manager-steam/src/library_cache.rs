//! `librarycache/<app>.json`: what the library page of a game last showed. Among
//! it is how many of all players have an achievement, for some of them or all.

use sa_mod_manager_foundation::app_error::AppError;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use crate::client_files;

/// How much of all players have each achievement, as far as the page had it.
pub(crate) fn read_global_percents(account: &Path, app_id: &str) -> Result<BTreeMap<String, f64>, AppError>
{
    let path = account.join("config").join("librarycache").join(format!("{app_id}.json"));
    let Some(text) = client_files::read_text(&path)? else
    {
        return Ok(BTreeMap::new());
    };
    let page: Value = serde_json::from_str(&text).map_err(|error| return AppError::Usage(format!("{app_id}.json: {error}")))?;
    let mut percents = BTreeMap::new();
    for part in page.as_array().into_iter().flatten()
    {
        let data = part.get(1).and_then(|part| return part.get("data"));
        match (part.get(0).and_then(Value::as_str), data)
        {
            (Some("achievements"), Some(Value::Object(lists))) =>
            {
                lists.values().filter_map(Value::as_array).flatten().for_each(|entry| return note(entry, &mut percents));
            }
            // One text that is itself JSON: the app, then pairs of id and entry.
            (Some("achievementmap"), Some(Value::String(map))) =>
            {
                let map: Value = serde_json::from_str(map).unwrap_or_default();
                let pairs = map.as_array().into_iter().flatten().filter_map(|app| return app.get(1)?.as_array()).flatten();
                pairs.filter_map(|pair| return pair.get(1)).for_each(|entry| return note(entry, &mut percents));
            }
            _ => {}
        }
    }
    return Ok(percents);
}

fn note(entry: &Value, percents: &mut BTreeMap<String, f64>)
{
    let id = entry.get("strID").and_then(Value::as_str);
    let percent = entry.get("flAchieved").and_then(Value::as_f64);
    // The page has a zero where Steam did not say.
    if let (Some(id), Some(percent)) = (id, percent.filter(|percent| return *percent > 0.0))
    {
        percents.insert(id.to_string(), percent);
    }
}
