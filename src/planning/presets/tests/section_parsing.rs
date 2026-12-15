//! Tests that sections, keys, comments and `=` inside values parse into entries.

use super::*;

#[test]
fn sections_keys_and_comments_parse()
{
    let text = "; comment\n[GLOBAL]\nUseEffect=1\nKeyWithEquals=a=b\nbad line\n[SHADERS]\nTechnique=Levels\n";
    let entries = parse_preset(text);
    assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
    let first = entries.first().expect("a [GLOBAL] entry");
    assert_eq!(first.section.as_deref(), Some("GLOBAL"));
    assert_eq!(first.key, "UseEffect");
    assert_eq!(entries.get(1).expect("the entry with `=` in its value").value, "a=b");
    assert_eq!(
        entries.get(SECOND_ENTRY_INDEX).expect("a [SHADERS] entry").section.as_deref(),
        Some("SHADERS")
    );
}
