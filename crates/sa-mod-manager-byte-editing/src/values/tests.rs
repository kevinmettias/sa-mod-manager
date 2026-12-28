use super::*;

fn kind(name: &str) -> ValueKind
{
    return ValueKind::parse(name).expect(name);
}

#[test]
fn a_value_comes_back_from_its_bytes()
{
    let cases = [
        ("u8", "200", "C8"),
        ("i8", "-1", "FF"),
        ("u16", "0x1234", "34 12"),
        ("u16be", "0x1234", "12 34"),
        ("i24", "-2", "FE FF FF"),
        ("u32", "4294967295", "FF FF FF FF"),
        ("i32be", "-2", "FF FF FF FE"),
        ("i64", "-9223372036854775808", "00 00 00 00 00 00 00 80"),
        ("u64", "18446744073709551615", "FF FF FF FF FF FF FF FF"),
        ("f16", "1.5", "00 3E"),
        ("f16", "65504", "FF 7B"),
        ("f32", "0.1", "CD CC CC 3D"),
        ("f32be", "-1", "BF 80 00 00"),
        ("f64", "2.5", "00 00 00 00 00 00 04 40"),
        ("text", "Grove", "47 72 6F 76 65"),
        ("latin1", "é", "E9"),
        ("utf16", "é!", "E9 00 21 00"),
        ("utf16be", "é!", "00 E9 00 21"),
        ("hex", "DE AD", "DE AD"),
    ];
    for (name, text, bytes) in cases
    {
        let encoded = kind(name).encode(text).expect(name);
        assert_eq!(hex(&encoded), bytes, "{name} {text}");
        let shown = kind(name).show(&encoded).expect(name);
        let expected = if text.starts_with("0x") { "4660" } else { text };
        assert_eq!(shown, expected, "{name}");
    }
}

#[test]
fn a_value_that_does_not_fit_is_refused()
{
    for (name, text) in [("u8", "256"), ("u8", "-1"), ("i16", "32768"), ("u32", "1.5"), ("f32", "one"), ("latin1", "€"), ("hex", "D? AD"), ("hex", "XY")]
    {
        assert!(kind(name).encode(text).is_err(), "{name} {text}");
    }
    assert!(ValueKind::parse("u7").expect_err("no kind").contains("u8, i8"));
}

#[test]
fn whole_numbers_are_read_the_ways_people_write_them()
{
    let cases = [("10", 10), ("0x10", 16), ("$10", 16), ("10h", 16), ("0b101", 5), ("0o17", 15), ("-0x8", -8), ("1_000'000", 1_000_000)];
    for (text, number) in cases
    {
        assert_eq!(parse_whole(text), Ok(number), "{text}");
    }
    for text in ["", "-", "0x", "--1", "0x-1", "ten"]
    {
        assert!(parse_whole(text).is_err(), "{text}");
    }
}

#[test]
fn a_half_is_the_nearest_there_is()
{
    let NumberKind::F16 = NumberKind::from_id("half").expect("known") else { panic!("another kind") };
    for bits in (0..0x7C00_u16).step_by(7)
    {
        let bytes = bits.to_le_bytes();
        let number = NumberKind::F16.decode(&bytes, Endian::Little).expect("a number");
        assert_eq!(NumberKind::F16.encode(number, Endian::Little).expect("fits"), bytes, "{number}");
    }
}

#[test]
fn text_ends_where_nothing_stands()
{
    assert_eq!(kind("text").show(b"CJ\0\xCC\xCC"), Some("CJ".to_string()));
    assert_eq!(kind("utf16").show(b"C\0J\0\0\0X\0"), Some("CJ".to_string()));
}

#[test]
fn a_typed_value_names_its_kind_first()
{
    assert_eq!(parse_typed("f32:1.5"), Ok((kind("f32"), "1.5".to_string())));
    assert_eq!(parse_typed("text:a:b"), Ok((kind("text"), "a:b".to_string())));
    assert_eq!(parse_typed("DE AD"), Ok((ValueKind::Bytes, "DE AD".to_string())));
    assert!(parse_typed("word9:1").is_err());
}
