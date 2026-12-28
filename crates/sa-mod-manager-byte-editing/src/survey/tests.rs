use super::*;

#[test]
fn a_part_that_is_packed_is_fuller_than_one_that_is_empty()
{
    let mut bytes = vec![0_u8; 4096];
    bytes.extend((0..=255_u8).cycle().take(4096));
    let (whole, blocks) = survey(&bytes, 2).expect("read");
    assert_eq!(whole.total, 8192);
    assert_eq!(whole.counts[0], 4096 + 16);
    let [empty, full] = blocks.as_slice() else { panic!("two blocks: {blocks:?}") };
    assert!(empty.entropy < 0.001 && full.entropy > 7.999, "{blocks:?}");
    assert_eq!([empty.at, full.at], [0, 4096]);
    let (none, blocks) = survey(&Vec::new(), 4).expect("read");
    assert!(none.total == 0 && blocks.is_empty() && none.entropy() < 0.001);
}

#[test]
fn texts_of_one_and_of_two_bytes_a_character_are_found()
{
    let mut bytes = b"\x01\x02Ballas\0ab\0\0".to_vec();
    bytes.extend("Vagos".encode_utf16().flat_map(u16::to_le_bytes));
    bytes.extend([0xFF, 0xFF]);
    bytes.extend(b"Aztecas");
    let found = texts(&bytes, 0..bytes.end(), 4, 100);
    let found: Vec<(u64, &str, TextKind)> = found.iter().map(|found| return (found.at, found.text.as_str(), found.kind)).collect();
    assert_eq!(found, [(2, "Ballas", TextKind::Utf8), (13, "Vagos", TextKind::Utf16), (25, "Aztecas", TextKind::Utf8)]);
    assert_eq!(texts(&bytes, 0..bytes.end(), 4, 1).len(), 1);
}
