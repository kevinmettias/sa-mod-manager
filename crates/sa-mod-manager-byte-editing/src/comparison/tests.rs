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
