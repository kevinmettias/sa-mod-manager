//! Readme load-order and conflict instructions become structured entries.

use super::*;

pub(super) const SAMPLE_CONFIDENCE: f32 = 0.8;

pub(super) const SAMPLE_ENTRY_COUNT: usize = 2;

pub(super) const SAMPLE_FIRST_LINE: usize = 7;

pub(super) const SAMPLE_SECOND_LINE: usize = 9;

pub(super) const SAMPLE_THIRD_LINE: usize = 11;

pub(super) const SAMPLE_CONFLICT_LINE: usize = 2;

#[test]
fn readme_load_after_instructions_become_order_entries()
{
    let instruction = ReadmeInstruction {
        source_readme: "Readme.txt".to_string(),
        line_number: SAMPLE_FIRST_LINE,
        action: ReadmeAction::LoadAfter,
        source: None,
        target: Some("Proper Fixes".to_string()),
        confidence: SAMPLE_CONFIDENCE,
        text: "Load after Proper Fixes.".to_string(),
        normalized_text: "load after proper fixes.".to_string(),
        confidence_reasons: Vec::new(),
    };
    let required = ReadmeInstruction {
        source_readme: "Readme.txt".to_string(),
        line_number: SAMPLE_SECOND_LINE,
        action: ReadmeAction::Requires,
        source: None,
        target: Some("CLEO".to_string()),
        confidence: SAMPLE_CONFIDENCE,
        text: "Requires CLEO.".to_string(),
        normalized_text: "requires cleo.".to_string(),
        confidence_reasons: Vec::new(),
    };
    let before = ReadmeInstruction {
        source_readme: "Readme.txt".to_string(),
        line_number: SAMPLE_THIRD_LINE,
        action: ReadmeAction::LoadBefore,
        source: None,
        target: Some("Overlay Loader".to_string()),
        confidence: SAMPLE_CONFIDENCE,
        text: "Load before Overlay Loader.".to_string(),
        normalized_text: "load before overlay loader.".to_string(),
        confidence_reasons: Vec::new(),
    };
    let entries = readme_order_entries(&[instruction, required, before]);
    assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
    let load_after = entries.first().expect("the load-after entry");
    assert_eq!(load_after.kind, crate::model::ReadmeOrderKind::After);
    assert_eq!(load_after.target, "Proper Fixes");
    assert!(load_after.evidence.contains("line 7"));
    let load_before = entries.get(1).expect("the load-before entry");
    assert_eq!(load_before.kind, crate::model::ReadmeOrderKind::Before);
    assert_eq!(load_before.target, "Overlay Loader");
    assert!(load_before.evidence.contains("line 11"));
}

#[test]
fn readme_conflict_instructions_become_entries()
{
    let conflict = |text: &str, line: usize| ReadmeInstruction {
        source_readme: "Incompatible Mods.txt".to_string(),
        line_number: line,
        action: ReadmeAction::Conflict,
        source: None,
        target: None,
        confidence: SAMPLE_CONFIDENCE,
        text: text.to_string(),
        normalized_text: text.to_ascii_lowercase(),
        confidence_reasons: Vec::new(),
    };
    let entries = readme_conflict_entries(&[
        conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
        conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
        conflict("These mods are not compatible", 1),
    ]);
    assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
    let listed = entries.first().expect("the deduplicated list entry");
    assert_eq!(listed.text, "-DXVK, DxWrapper");
    assert!(listed.evidence.contains("line 2"));
    assert_eq!(
        entries.get(1).expect("the sentence entry").text,
        "These mods are not compatible"
    );
}
