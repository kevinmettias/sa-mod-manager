use super::*;

/// What a save is mostly like: numbers of four bytes, most of them small, and some empty room.
fn save(length: usize) -> Vec<u8>
{
    let mut number = 7_u64;
    let mut save = Vec::new();
    while save.len() < length
    {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let [.., kind, one, other, third] = number.to_le_bytes();
        match kind % 5
        {
            0 => save.extend([one, 0, 0, 0]),
            1 => save.extend([one, other % 40, 0, 0]),
            2 => save.extend([0; 4]),
            3 => save.extend([one, other, 0x80 | third % 64, 0x3F]),
            _ => save.extend([one, other, third, kind]),
        }
    }
    save.truncate(length);
    return save;
}

fn noise(length: usize) -> Vec<u8>
{
    let mut number = 11_u64;
    return (0..length).map(|_| {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        return number.to_le_bytes()[6];
    }).collect();
}

#[test]
fn a_key_over_a_save_is_found_whatever_its_length()
{
    for key in [&[0x5A][..], &[0x13, 0x37], b"SECRET!", &[0xDE, 0xAD, 0xBE, 0xEF], &noise(32), &noise(100)]
    {
        let hidden = with_key(&save(40_000), key);
        assert_eq!(find_key(&hidden), Some(LaidKey { key: key.to_vec(), from: 0, is_text: false }), "{key:02x?}");
        assert_eq!(with_key(&hidden, key), save(40_000), "the same key takes it off again");
    }
}

#[test]
fn rows_of_equal_records_are_not_taken_for_the_key()
{
    // Records of 64 bytes that differ only here and there, as a list of vehicles or people is.
    let records: Vec<u8> = (0..600_usize).flat_map(|index| {
        let mut record: Vec<u8> = (0..24).map(|place: usize| return u8::try_from((place * 37 + 11) % 251).expect("small")).collect();
        record.resize(64, 0);
        record[3] = u8::try_from(index % 256).expect("small");
        record[30] = u8::try_from(index * 7 % 256).expect("small");
        return record;
    }).collect();
    for key in [&b"AABA"[..], &[0x91, 0x0F, 0x22], &noise(16)]
    {
        assert_eq!(find_key(&with_key(&records, key)).map(|found| return found.key), Some(key.to_vec()), "{key:02x?}");
    }
}

#[test]
fn a_header_without_the_key_is_left_out()
{
    let key = b"hidden";
    let header = [&b"SAVE"[..], &3_u32.to_le_bytes(), &20_000_u32.to_le_bytes(), &[0; 8]].concat();
    let file = [header.as_slice(), &with_key(&save(20_000), key)].concat();
    assert_eq!(find_key(&file), Some(LaidKey { key: key.to_vec(), from: 20, is_text: false }));
}

#[test]
fn a_key_over_text_is_found_too()
{
    let text = "<save>\n  <player name=\"Johnny Gat\" money=\"48594\" health=\"100\"/>\n  <vehicle model=\"infernus\" colour=\"red\" x=\"2495.3\" y=\"-1687.2\"/>\n  <mission id=\"17\" state=\"done\"/>\n</save>\n".repeat(30);
    for key in [&b"k3y"[..], &[0xAA], &[0x01, 0xFE, 0x33, 0x70, 0x99]]
    {
        let found = find_key(&with_key(text.as_bytes(), key)).expect("a key");
        assert_eq!((found.key.as_slice(), found.from, found.is_text), (key, 0, true));
    }
}

#[test]
fn what_has_no_key_is_told_apart()
{
    assert_eq!(find_key(&save(40_000)), None, "a plain save");
    assert_eq!(find_key("a text that anybody can read, line after line\n".repeat(200).as_bytes()), None);
    assert_eq!(find_key(&noise(200_000)), None, "packed, or encrypted well");
    assert_eq!(find_key(&[0xFF; 5000]).map(|found| return found.key), Some(vec![0xFF]), "the same byte everywhere can be nothing but a key");
    assert_eq!(find_key(&[]), None);
    assert_eq!(find_key(&noise(30)), None, "too short to say");
}
