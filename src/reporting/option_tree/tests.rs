//! Unit tests for rendering option paths as an indented report tree.

use super::*;

/// Fixture values: the report lines under judgment are what these name.
const THIRD_LINE_INDEX: usize = 2;

const FOURTH_LINE_INDEX: usize = 3;

#[test]
fn option_paths_render_as_an_indented_tree()
{
    let options = vec![
        "optionals/Optional presets/motion blur".to_string(),
        "optionals/ENB presets".to_string(),
        "Standalone".to_string(),
        "optionals".to_string(),
    ];
    let lines = option_tree_lines(&options);
    // Sorted so a parent always precedes its children.
    assert_eq!(lines.first().map(String::as_str), Some("Standalone"));
    assert_eq!(lines.get(1).map(String::as_str), Some("optionals"));
    assert_eq!(lines.get(THIRD_LINE_INDEX).map(String::as_str), Some("  optionals/ENB presets"));
    // Only ancestors that are themselves options add indentation.
    assert_eq!(
        lines.get(FOURTH_LINE_INDEX).map(String::as_str),
        Some("  optionals/Optional presets/motion blur")
    );
}
