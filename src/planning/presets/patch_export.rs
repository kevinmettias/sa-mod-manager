//! A preset mix exported as a portable profile patch document.

use crate::planning::patches::parse_profile_patches;
use crate::prelude::AppError;
use std::collections::BTreeMap;
use super::{PresetEntry, selected_mix_patches};

/// A mix expressed as a portable profile patch document, so a profile can
/// import it with `profile-import-patches` instead of materializing a new
/// config file. Validated through the same parser the runner uses.
pub(crate) fn preset_patch_document(
    base_text: &str,
    overlay: &[PresetEntry],
    selectors: &[String],
    target: &str,
) -> Result<serde_json::Value, AppError>
{
    let patches = selected_mix_patches(base_text, overlay, selectors).patches;
    let operations: Vec<serde_json::Value> = patches
        .iter()
        .map(|patch| {
            let mut object = serde_json::Map::new();
            object.insert(
                "op".to_string(),
                serde_json::Value::String("set-key".to_string()),
            );
            if let Some(key) = &patch.key
            {
                object.insert("key".to_string(), serde_json::Value::String(key.clone()));
            }
            if let Some(value) = &patch.value
            {
                object.insert(
                    "value".to_string(),
                    serde_json::Value::String(value.clone()),
                );
            }
            if let Some(section) = &patch.section
            {
                object.insert(
                    "section".to_string(),
                    serde_json::Value::String(section.clone()),
                );
            }
            return serde_json::Value::Object(object);
        })
        .collect();
    let mut targets = serde_json::Map::new();
    targets.insert(target.to_string(), serde_json::Value::Array(operations));
    let mut document = serde_json::Map::new();
    document.insert("patches".to_string(), serde_json::Value::Object(targets));
    let document = serde_json::Value::Object(document);
    let extra: BTreeMap<String, serde_json::Value> = document
        .as_object()
        .map(|object| {
            object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default();
    parse_profile_patches(&extra)?;
    return Ok(document);
}
