//! Fields of less than a byte.

use crate::trials::{at, found_pattern, found_template, shown};
use crate::{FieldValue, Outcome};

fn values(outcome: &Outcome, path: &str) -> Vec<u128>
{
    return at(outcome, path)
        .children
        .iter()
        .filter_map(|field| {
            return match field.value
            {
                FieldValue::Bits { value, .. } => Some(value),
                _ => None,
            };
        })
        .collect();
}

#[test]
fn a_bitfield_begins_with_the_lowest_bit()
{
    let bytes = [0b1010_0101, 0b0000_1111, 0xFF];
    let text = "
        enum Color : u8 { Red = 1, Green = 5 };
        bitfield Flags { low : 4; middle : 4; padding : 2; bool set : 1; signed minus : 1; Color color : 4; };
        Flags flags @ 0; u8 after @ sizeof(flags);";
    let outcome = found_pattern(text, &bytes);
    let flags = at(&outcome, "flags");
    assert_eq!((flags.at, flags.length), (0, 2));
    assert_eq!(shown(&outcome, "flags/low", &bytes), "5");
    assert_eq!(shown(&outcome, "flags/middle", &bytes), "10");
    assert_eq!(shown(&outcome, "flags/set", &bytes), "true");
    assert_eq!(shown(&outcome, "flags/minus", &bytes), "-1");
    assert_eq!(shown(&outcome, "flags/color", &bytes), "0");
    let FieldValue::Bits { from, count, .. } = at(&outcome, "flags/middle").value else { panic!("no bits") };
    assert_eq!((from, count), (4, 4));
    assert_eq!(at(&outcome, "after").at, 2);
}

#[test]
fn a_bitfield_may_run_the_other_way()
{
    let bytes = [0b1010_0101, 0b1100_0000];
    let text = "
        import std.core;
        bitfield Turned { a : 4; b : 6; c : 6; } [[bitfield_order(std::core::BitfieldOrder::MostToLeastSignificant, 16)]];
        be Turned turned @ 0;";
    let outcome = found_pattern(text, &bytes);
    assert_eq!(values(&outcome, "turned"), [0b1010, 0b01_0111, 0]);
    // The value can be found again with what the field says about its bits.
    for (field, wanted) in at(&outcome, "turned").children.iter().zip([0b1010_u128, 0b01_0111, 0])
    {
        let FieldValue::Bits { from, count, .. } = field.value else { panic!("no bits") };
        let whole = u32::from(u16::from_be_bytes(bytes));
        let of_field = if field.length == 1 { u32::from(bytes[usize::try_from(field.at).expect("small")]) } else { whole };
        assert_eq!(u128::from((of_field >> from) & ((1 << count) - 1)), wanted, "{field:?}");
    }
}

#[test]
fn a_bitfield_has_conditions_and_other_bitfields()
{
    let bytes = [0b0110_1101, 0b1];
    let text = "
        bitfield Inner { x : 2; y : 1; };
        bitfield Outer { kind : 1; if (kind == 1) { more : 2; } else { less : 7; } Inner inner; rest : 2; u8 sum = more + rest; };
        Outer outer @ 0;";
    let outcome = found_pattern(text, &bytes);
    assert_eq!(shown(&outcome, "outer/more", &bytes), "2");
    assert_eq!(shown(&outcome, "outer/inner/x", &bytes), "1");
    assert_eq!(shown(&outcome, "outer/inner/y", &bytes), "1");
    assert_eq!(shown(&outcome, "outer/rest", &bytes), "1");
}

#[test]
fn bits_after_a_colon_share_the_number_they_are_in()
{
    let bytes = [0x21, 0x43, 0x65, 0x87, 0xAB, 0xCD];
    let outcome = found_template("struct { uint a : 4; uint b : 12; uint : 8; uint c : 8; uchar d : 4; uchar e : 4; uchar f; } bits;", &bytes);
    assert_eq!(values(&outcome, "bits"), [0x1, 0x432, 0x87, 0xB, 0xA]);
    assert_eq!(at(&outcome, "bits/f").at, 5);
    let outcome = found_template("BigEndian(); struct { ushort a : 4; ushort b : 12; } bits;", &bytes);
    assert_eq!(values(&outcome, "bits"), [0x2, 0x143]);
    let outcome = found_template("BitfieldLeftToRight(); struct { ushort a : 4; ushort b : 12; } bits;", &bytes);
    assert_eq!(values(&outcome, "bits"), [0x4, 0x321]);
}

#[test]
fn bits_without_padding_go_on_in_the_next_number()
{
    let bytes = [0xFF, 0x01, 0x80];
    let outcome = found_template("BitfieldDisablePadding(); struct { uchar a : 6; uchar b : 6; uchar c : 4; } bits;", &bytes);
    assert_eq!(values(&outcome, "bits"), [0x3F, 0b00_0111, 0]);
    let outcome = found_template("struct { uchar a : 6; uchar b : 6; uchar c : 4; } bits;", &bytes);
    assert_eq!(values(&outcome, "bits"), [0x3F, 1, 0]);
    let outcome = found_template("enum <uint> Kind { A, B, C }; struct { Kind kind : 2; uint rest : 30; } bits;", &[2, 0, 0, 0]);
    assert_eq!(shown(&outcome, "bits/kind", &[2, 0, 0, 0]), "C (2)");
}
