use super::*;

fn document(text: &str) -> Document<Vec<u8>>
{
    return Document::new(text.as_bytes().to_vec());
}

fn text(document: &Document<Vec<u8>>) -> String
{
    let mut written = Vec::new();
    document.write_to(&mut written).expect("written");
    return String::from_utf8(written).expect("text");
}

#[test]
fn bytes_are_overwritten_put_in_and_taken_out()
{
    let mut edited = document("the quick fox");
    edited.overwrite(4, b"QUICK").expect("inside");
    assert_eq!(text(&edited), "the QUICK fox");
    assert!(edited.keeps_places());
    edited.insert(10, b"brown ").expect("inside");
    assert_eq!(text(&edited), "the QUICK brown fox");
    assert!(!edited.keeps_places());
    edited.remove(0..4).expect("inside");
    assert_eq!(text(&edited), "QUICK brown fox");
    assert_eq!(edited.length(), 15);
    assert_eq!(edited.changed_stretches(), [ChangedStretch { at: 0, length: 5 }, ChangedStretch { at: 6, length: 6 }]);
}

#[test]
fn what_is_written_over_the_end_makes_it_longer()
{
    let mut edited = document("abc");
    edited.overwrite(2, b"XYZ").expect("inside");
    assert_eq!(text(&edited), "abXYZ");
    edited.insert(5, b"!").expect("at the end");
    assert_eq!(text(&edited), "abXYZ!");
    assert!(edited.insert(9, b"?").is_err());
    assert!(edited.remove(5..9).is_err());
    assert_eq!(text(&edited), "abXYZ!", "a refused change changes nothing");
}

#[test]
fn every_change_can_be_taken_back_and_made_again()
{
    let mut edited = document("0123456789");
    edited.overwrite(3, b"abc").expect("inside");
    edited.remove(8..10).expect("inside");
    assert_eq!(edited.undo_labels().collect::<Vec<_>>(), ["Delete", "Overwrite"]);
    assert_eq!(edited.undo(), Some(8));
    assert_eq!(text(&edited), "012abc6789");
    assert_eq!(edited.undo(), Some(3));
    assert_eq!(edited.undo(), None);
    assert_eq!(text(&edited), "0123456789");
    assert_eq!(edited.redo(), Some(3));
    assert_eq!(edited.redo(), Some(8));
    assert_eq!(edited.redo(), None);
    assert_eq!(text(&edited), "012abc67");
}

#[test]
fn it_is_changed_until_it_is_written_down_and_again_when_that_is_taken_back()
{
    let mut edited = document("0123");
    assert!(!edited.is_changed());
    edited.overwrite(0, b"x").expect("inside");
    assert!(edited.is_changed());
    edited.mark_written();
    assert!(!edited.is_changed());
    edited.undo();
    assert!(edited.is_changed());
    edited.redo();
    assert!(!edited.is_changed());
    edited.undo();
    edited.overwrite(1, b"y").expect("inside");
    assert!(edited.is_changed(), "the state that was written down is gone");
}

#[test]
fn several_changes_are_one_step()
{
    let mut edited = document("a-b-c");
    edited.replace_all("Replace", &[(1..2, b"++".to_vec()), (3..4, Vec::new())]).expect("inside");
    assert_eq!(text(&edited), "a++bc");
    assert!(edited.replace_all("Replace", &[(0..3, Vec::new()), (2..4, Vec::new())]).is_err());
    edited.undo();
    assert_eq!(text(&edited), "a-b-c");
}

#[test]
fn a_new_content_changes_only_what_differs()
{
    let mut edited = Document::new(b"one two three".to_vec());
    edited.replace_content("Patch", b"one TWO threE").expect("it can be read");
    assert_eq!(edited.changed_stretches(), [ChangedStretch { at: 4, length: 3 }, ChangedStretch { at: 12, length: 1 }]);
    edited.replace_content("Patch", b"four").expect("it can be read");
    assert_eq!(text(&edited), "four");
    edited.undo();
    assert_eq!(text(&edited), "one TWO threE");
    edited.undo();
    assert!(!edited.is_changed());
}

#[test]
fn many_random_changes_give_what_a_plain_list_of_bytes_gives()
{
    let mut plain: Vec<u8> = (0..=255).collect();
    let mut edited = Document::new(plain.clone());
    let mut number = 12_345_u64;
    let mut next = |below: usize| {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        return usize::try_from(number >> 33).expect("small").checked_rem(below.max(1)).expect("not zero");
    };
    for turn in 0..400_u32
    {
        let start = next(plain.len());
        let end = start.saturating_add(next(9)).min(plain.len());
        let bytes: Vec<u8> = turn.to_le_bytes().into_iter().take(next(5)).collect();
        plain.splice(start..end, bytes.iter().copied());
        edited.replace("Change", wide(start)..wide(end), &bytes).expect("inside");
        let middle = next(plain.len());
        assert_eq!(edited.bytes_up_to(wide(middle), 40), plain.iter().skip(middle).take(40).copied().collect::<Vec<_>>());
    }
    assert_eq!(edited.bytes(0, plain.len()), Some(plain));
    while edited.undo().is_some() {}
    assert_eq!(edited.bytes(0, 256), Some((0..=255).collect()));
}
