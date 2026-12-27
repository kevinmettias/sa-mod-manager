//! Tests that a capped evidence list counts the lines it leaves out.

use super::*;

#[test]
fn capped_evidence_counts_what_it_leaves_out()
{
    let entries = (1..=SAMPLE_ENTRY_COUNT).map(|entry_index| format!("entry {entry_index}")).collect();
    let capped = capped_evidence(entries, EVIDENCE_LIMIT, "entry(s)");
    assert_eq!(capped.len(), EVIDENCE_LIMIT + 1);
    let [.., last_kept, note] = capped.as_slice() else
    {
        panic!("expected the kept lines and a note, got {capped:?}");
    };
    assert_eq!(last_kept, "entry 5");
    assert_eq!(note, "… 2 more entry(s)");
    assert_eq!(
        capped_evidence(vec!["only".to_string()], EVIDENCE_LIMIT, "entry(s)"),
        vec!["only".to_string()],
        "a list shorter than the limit gains no note"
    );
}
