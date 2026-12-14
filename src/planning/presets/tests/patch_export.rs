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
    let operations = document["patches"]["Presets/custom.ini"]
        .as_array()
        .fixture("operations");
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0]["op"], "set-key");
    assert_eq!(operations[0]["key"], "Sharp");
    assert_eq!(operations[0]["value"], "5");
    assert_eq!(operations[0]["section"], "EFFECT");
}
