use super::*;

/// Bytes that look like those of a save.
fn content(length: usize) -> Vec<u8>
{
    return (0..length).map(|index| return u8::try_from((index * index / 7 + index) % 251).expect("small")).collect();
}

fn found(bytes: &[u8], others: &[&[u8]]) -> Vec<String>
{
    return find_rules(bytes, others, &|_| return true).iter().map(ToString::to_string).collect();
}

fn with_rule(text: &str, length: usize) -> Vec<u8>
{
    let rule = ChecksumRule::parse(text).expect("a rule");
    let mut bytes = content(length);
    let value = rule.compute(&bytes).expect("computed");
    let stored = rule.stored_in(bytes.end()).expect("long enough");
    let start = usize::try_from(stored.start).expect("small");
    bytes[start..start + value.len()].copy_from_slice(&value);
    assert!(rule.fits(&bytes), "{text}");
    return bytes;
}

#[test]
fn each_way_gives_what_it_is_known_to_give()
{
    let known = [
        ("sum8", "dd"), ("sum16", "01dd"), ("sum32", "000001dd"), ("sum32-words", "6c6a689f"), ("xor8", "31"), ("xor32-words", "0c04043d"), ("crc16-ccitt", "29b1"),
        ("crc16-modbus", "4b37"), ("crc32", "cbf43926"), ("crc32-jam", "340bc6d9"), ("crc32-zero", "2dfd2d88"), ("crc32-zero-turned", "d202d277"), ("crc32c", "e3069283"),
        ("crc32-bzip2", "fc891918"), ("crc32-mpeg2", "0376e6e7"), ("crc32-high", "89a1897f"), ("adler32", "091e01de"), ("fnv1a-32", "bb86b11c"), ("fnv1-32", "24148816"),
        ("djb2", "35cdbb82"), ("crc64-xz", "995dc9bbdf1939fa"), ("fnv1a-64", "06d5573923c6cdfc"), ("md5", "25f9e794323b453885f5181f1b624d0b"),
        ("sha1", "f7c3bc1d808e04732adf679965ccc34ca7ae3441"), ("sha256", "15e2b0d3c33891ebb0f1ef609ec419420c20e320ce94c65fbc8c3312448eb225"),
    ];
    assert_eq!(known.map(|(id, _)| return id), Way::ALL.map(Way::id));
    for (id, expected) in known
    {
        let way = Way::from_id(id).expect("known");
        let mut machine = Machine::of(way);
        // In two pieces, as a file is read.
        machine.take(b"12345");
        machine.take(b"6789");
        let value: String = machine.value(way).expect("its own").iter().map(|byte| return format!("{byte:02x}")).collect();
        assert_eq!(value, expected, "{id}");
        assert_eq!(expected.len(), way.size() * 2, "{id}");
    }
}

#[test]
fn a_rule_is_written_and_read()
{
    for text in ["crc32 0x8..end at 0x4", "sum32 0x0..end-0x4 at end-0x4", "adler32 be 0x10..end at 0x0", "md5 0x0..end at 0x10 as zero", "crc32-jam 0x0..end at 0xc left out"]
    {
        assert_eq!(ChecksumRule::parse(text).expect(text).to_string(), text);
    }
    for (text, why) in [("", "is written like"), ("crc33 0..end at 4", "is no way"), ("crc32 0..end", "is written like"), ("crc32 0..end at 4 as one", "as zero"), ("crc32 x..end at 4", "x")]
    {
        assert!(ChecksumRule::parse(text).expect_err(text).contains(why), "{text}");
    }
    let rule = ChecksumRule::parse("crc32 0x8..end at 0x4").expect("a rule");
    assert!(rule.compute(&vec![0; 6]).expect_err("too short").contains("too short"));
    let endless = ChecksumRule::parse("crc32 0x4..0xffffffffffff at 0x0").expect("a rule");
    assert!(endless.compute(&content(100)).expect_err("too many zeros").contains("no game does"));
}

#[test]
fn the_checksum_of_a_file_is_found()
{
    let rules = [
        "crc32 0x8..end at 0x4", "sum32 0x0..end-0x4 at end-0x4", "adler32 be 0x4..end at 0x0", "crc32-mpeg2 0x0..end at 0x10 as zero", "crc32-jam 0x0..end at 0xc left out",
        "fnv1a-64 0x0..end-0x14 at end-0x14", "md5 0x10..end at 0x0", "sha1 0x0..end-0x14 at end-0x14", "sum32-words 0x200..end at 0x20", "crc64-xz 0x0..end at 0x8 as zero",
    ];
    for text in rules
    {
        let bytes = with_rule(text, 3001);
        assert_eq!(found(&bytes, &[]).first().map(String::as_str), Some(text));
    }
    // The game computes it over a buffer that is larger than the file.
    let text = "crc32-zero 0x4..0xc00 at 0x0";
    assert_eq!(found(&with_rule(text, 3001), &[]), [text]);
    assert_eq!(found(&content(3001), &[]), [] as [&str; 0]);
    assert_eq!(found(&[], &[]), [] as [&str; 0]);
    assert_eq!(found(&[0; 900], &[]), [] as [&str; 0], "zeros fit many rules and say nothing");
}

#[test]
fn a_short_checksum_needs_a_second_file()
{
    let text = "crc16-ccitt 0x2..end at 0x0";
    let (one, other) = (with_rule(text, 900), with_rule(text, 1234));
    assert!(!found(&one, &[]).contains(&text.to_string()));
    assert_eq!(found(&one, &[&other]), [text]);
    let sum = "sum32 0x0..end-0x4 at end-0x4";
    assert_eq!(found(&with_rule(sum, 900), &[&with_rule(sum, 1234)]), [sum], "and not its lower half");
    // And one file that has another rule leaves nothing.
    assert_eq!(found(&with_rule("crc32 0x8..end at 0x4", 900), &[&content(900)]), [] as [&str; 0]);
    // One byte is right by chance in one of 256 files, so it takes two others.
    let text = "xor8 0x0..end-0x1 at end-0x1";
    let (one, other, third) = (with_rule(text, 900), with_rule(text, 1234), with_rule(text, 777));
    assert!(!found(&one, &[&other]).contains(&text.to_string()));
    assert!(found(&one, &[&other, &third]).contains(&text.to_string()));
}

#[test]
fn a_search_can_be_ended()
{
    let bytes = with_rule("crc32 0x8..end at 0x4", 3000);
    assert_eq!(find_rules(&bytes, &[], &|_| return false), []);
}
