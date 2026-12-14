//! Tests that sections, keys, comments and `=` inside values parse into entries.

use super::*;

#[test]
fn sections_keys_and_comments_parse()
{
    let text = "; comment\n[GLOBAL]\nUseEffect=1\nKeyWithEquals=a=b\nbad line\n[SHADERS]\nTechnique=Levels\n";
    let entries = parse_preset(text);
    assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
    assert_eq!(entries[0].section.as_deref(), Some("GLOBAL"));
    assert_eq!(entries[0].key, "UseEffect");
    assert_eq!(entries[1].value, "a=b");
    assert_eq!(entries[SECOND_ENTRY_INDEX].section.as_deref(), Some("SHADERS"));
}
