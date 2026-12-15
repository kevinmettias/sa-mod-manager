//! Tests that a mix exports as a profile patch document.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_mix_exports_as_a_profile_patch_document()
{
    let base = "[EFFECT]\nSharp=1\n";
    let overlay = parse_preset("[EFFECT]\nSharp=5\n");
    let document =
        preset_patch_document(base, &overlay, &[], "Presets/custom.ini").fixture("document");
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get("Presets/custom.ini"))
        .and_then(serde_json::Value::as_array)
        .fixture("operations");
    assert_eq!(operations.len(), 1);
    let operation = operations.first().fixture("one operation");
    assert_eq!(operation.get("op"), Some(&serde_json::json!("set-key")));
    assert_eq!(operation.get("key"), Some(&serde_json::json!("Sharp")));
    assert_eq!(operation.get("value"), Some(&serde_json::json!("5")));
    assert_eq!(operation.get("section"), Some(&serde_json::json!("EFFECT")));
}
