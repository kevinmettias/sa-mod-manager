use super::*;

/// What the authors of these checks give for the digits 1 to 9.
const OF_THE_DIGITS: [(&str, &str); 16] = [
    ("sum8", "dd"),
    ("sum16", "01dd"),
    ("sum32", "000001dd"),
    ("xor8", "31"),
    ("crc16-ccitt", "29b1"),
    ("crc16-modbus", "4b37"),
    ("crc32", "cbf43926"),
    ("crc32c", "e3069283"),
    ("crc64-xz", "995dc9bbdf1939fa"),
    ("adler32", "091e01de"),
    ("fnv1a-32", "bb86b11c"),
    ("fnv1a-64", "06d5573923c6cdfc"),
    ("md5", "25f9e794323b453885f5181f1b624d0b"),
    ("sha1", "f7c3bc1d808e04732adf679965ccc34ca7ae3441"),
    ("sha256", "15e2b0d3c33891ebb0f1ef609ec419420c20e320ce94c65fbc8c3312448eb225"),
    (
        "sha512",
        "d9e6762dd1c8eaf6d61b3c6192fc408d4d6d5f1176d0c29169bc24e71c3f274ad27fcd5811b313d681f7e55ec02d73d499c95455b6b5bb503acf574fba8ffe85",
    ),
];

#[test]
fn each_check_gives_what_it_is_known_to_give()
{
    let bytes = b"123456789".to_vec();
    let found = digests(&bytes, 0..bytes.end(), &DigestKind::ALL).expect("read");
    let found: Vec<(&str, &str)> = found.iter().map(|(kind, text)| return (kind.id(), text.as_str())).collect();
    assert_eq!(found, OF_THE_DIGITS);
}

#[test]
fn a_stretch_is_checked_without_what_is_around_it()
{
    let bytes = b"xx123456789yy".to_vec();
    let found = digests(&bytes, 2..11, &[DigestKind::Crc32]).expect("read");
    assert_eq!(found, [(DigestKind::Crc32, "cbf43926".to_string())]);
    assert_eq!(DigestKind::from_id("crc32"), Some(DigestKind::Crc32));
    assert_eq!(DigestKind::from_id("crc33"), None);
}
