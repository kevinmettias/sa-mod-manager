//! Patch documents that keep a losing provider's values for a conflicting file.

use super::{Explanation, ProviderDifference, BTreeSet, pair_lines_by_key, key_value_of_line};

/// The line-level evidence for one mod in one conflict: the matching target's
/// `loser` differences. Shared by the UI's inline preview and "Keep mine" so
/// both show and apply exactly the same values.
pub(crate) fn losing_differences_for_mod(
    explanation: &Explanation,
    mod_id: &str,
    target: &str,
) -> Vec<ProviderDifference>
{
    let Some(matched) = explanation
        .matches
        .iter()
        .find(|matched| matched.target.eq_ignore_ascii_case(target))
    else {
        return Vec::new();
    };
    return matched
        .differences
        .iter()
        .filter(|difference| difference.role == "loser" && difference.mod_id == mod_id)
        .cloned()
        .collect();
}

/// A portable patch document that keeps a losing provider's values: every key
/// the winner overrides on the losing side becomes a `set-key` operation with
/// that provider's value, applied after all copies. The output is the same
/// format `profile-import-patches` reads, so a conflict can become a patch in
/// one step without hand-writing offsets.
pub(crate) fn patch_template_for_target(
    target: &str,
    differences: &[ProviderDifference],
) -> serde_json::Value
{
    let mut operations: Vec<serde_json::Value> = Vec::new();
    let mut seen: BTreeSet<(Option<String>, String, String)> = BTreeSet::new();
    for difference in differences.iter().filter(|item| item.role == "loser")
    {
        for pair in pair_lines_by_key(&difference.winner_lines, &difference.loser_lines)
        {
            let (Some(_winner), Some(loser)) = (&pair.winner, &pair.loser) else {
                continue;
            };
            let Some((key, value)) = key_value_of_line(&loser.text) else {
                continue;
            };
            if !seen.insert((loser.section.clone(), key.clone(), value.clone()))
            {
                continue;
            }
            let mut operation = serde_json::json!({
                "op": "set-key",
                "key": key,
                "value": value,
            });
            if let (Some(section), Some(fields)) = (&loser.section, operation.as_object_mut())
            {
                fields.insert("section".to_string(), serde_json::Value::String(section.clone()));
            }
            operations.push(operation);
        }
    }
    return serde_json::json!({
        "version": 1,
        "patches": { target: operations },
    });
}

/// A one-setting patch document for a key/value line the user chose to keep
/// from a losing provider — the same `set-key` shape `profile-import-patches`
/// reads, so the Conflicts tab's per-line action and the bulk template agree.
pub(crate) fn single_value_patch_document(
    target: &str,
    key: &str,
    value: &str,
    section: Option<&str>,
) -> serde_json::Value
{
    let mut operation = serde_json::json!({ "op": "set-key", "key": key, "value": value });
    if let (Some(section), Some(fields)) = (section, operation.as_object_mut())
    {
        fields.insert("section".to_string(), serde_json::Value::String(section.to_string()));
    }
    let mut targets = serde_json::Map::new();
    targets.insert(
        target.to_string(),
        serde_json::json!([operation]),
    );
    let mut document = serde_json::Map::new();
    document.insert("version".to_string(), serde_json::json!(1));
    document.insert("patches".to_string(), serde_json::Value::Object(targets));
    return serde_json::Value::Object(document);
}
