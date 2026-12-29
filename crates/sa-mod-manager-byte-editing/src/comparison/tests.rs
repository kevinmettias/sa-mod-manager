use super::*;

/// Bytes in which no sixteen in a row come twice.
fn noise(length: usize) -> Vec<u8>
{
    let mut number = 99_u64;
    let next = || {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        return number.to_le_bytes()[6];
    };
    return std::iter::repeat_with(next).take(length).collect();
}

fn difference(first: Range<u64>, second: Range<u64>) -> Difference
{
    return Difference { first, second };
}

#[test]
fn bytes_at_the_same_places_are_compared()
{
    let first = noise(200_000);
    let mut second = first.clone();
    second[70_000] ^= 1;
    second[70_001] ^= 1;
    second[199_999] ^= 1;
    assert_eq!(by_place(&first, &first.clone()), []);
    assert_eq!(by_place(&first, &second), [difference(70_000..70_002, 70_000..70_002), difference(199_999..200_000, 199_999..200_000)]);
    second.truncate(100);
    assert_eq!(by_place(&first, &second), [difference(100..200_000, 100..100)]);
}

#[test]
fn what_was_put_in_and_taken_out_is_found()
{
    let first = noise(5_000);
    let mut second = first.clone();
    second.splice(1_000..1_000, *b"new bytes");
    assert_eq!(with_moves(&first, &second), [difference(1_000..1_000, 1_000..1_009)]);
    second.drain(3_009..3_109);
    second[4_000] ^= 0xFF;
    assert_eq!(with_moves(&first, &second), [
        difference(1_000..1_000, 1_000..1_009),
        difference(3_000..3_100, 3_009..3_009),
        difference(4_091..4_092, 4_000..4_001),
    ]);
    assert_eq!(with_moves(&first, &first), []);
}

#[test]
fn files_with_nothing_in_common_differ_as_a_whole()
{
    assert_eq!(with_moves(b"aaaa", b"bb"), [difference(0..4, 0..2)]);
    assert_eq!(with_moves(b"", b"bb"), [difference(0..0, 0..2)]);
    assert_eq!(with_moves(b"start-one-end", b"start-two!-end"), [difference(6..9, 6..10)]);
}

#[test]
fn what_the_other_file_has_is_taken_over()
{
    use crate::document::Document;
    let after = |first: &[u8], second: &[u8], differences: Vec<Difference>, only: Option<Range<u64>>| {
        let mut document = Document::new(first.to_vec());
        let changes = taken_over(&second, &differences, only.as_ref()).expect("read");
        document.replace_all("taken over", &changes).expect("changed");
        return String::from_utf8(document.bytes_up_to(0, 100)).expect("letters");
    };
    let (one, other) = (b"money 100, health 50".as_slice(), b"money 999, health 77 and more".as_slice());
    let places = || return by_place(&one, &other);
    assert_eq!(after(one, other, places(), None), "money 999, health 77 and more");
    assert_eq!(after(one, other, places(), Some(0..10)), "money 999, health 50");
    assert_eq!(after(one, other, places(), Some(7..8)), "money 190, health 50", "one letter of a longer difference");
    assert_eq!(after(one, other, places(), Some(12..13)), "money 100, health 50", "nothing differs there");
    // With bytes that were put in between, one difference is taken as a whole.
    let (one, other) = (b"0123456789abcdef-money 100-0123456789abcdef".as_slice(), b"0123456789abcdef-lots of money 100-0123456789abcdef".as_slice());
    assert_eq!(after(one, other, with_moves(one, other), Some(17..18)), String::from_utf8_lossy(other));
}

#[test]
fn what_changes_anyway_is_left_out()
{
    let same = |from: u64, to: u64| return Difference { first: from..to, second: from..to };
    let differences = [same(10, 20), same(30, 34), Difference { first: 90..90, second: 90..95 }];
    assert_eq!(without(&differences, &[]), differences);
    assert_eq!(without(&differences, &[12..14, 16..40]), [same(10, 12), same(14, 16), differences[2].clone()]);
    assert_eq!(without(&differences, &[0..100]), []);
    let shifted = Difference { first: 10..14, second: 110..114 };
    assert_eq!(without(&[shifted], &[11..12]), [Difference { first: 10..11, second: 110..111 }, Difference { first: 12..14, second: 112..114 }]);
    assert_eq!(joined(vec![5..9, 1..3, 3..4, 8..12, 20..21]), [1..4, 5..12, 20..21]);
}
