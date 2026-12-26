use super::decode;

#[test]
fn literals_and_copies_are_unpacked()
{
    // "abcd", a copy of 4 + 2 bytes from 4 back, then the last literals "xy".
    let block = [0x42, b'a', b'b', b'c', b'd', 4, 0, 0x20, b'x', b'y'];
    assert_eq!(decode(&block, 12).as_deref(), Ok(b"abcdabcdabxy".as_slice()));
}

#[test]
fn long_runs_and_overlapping_copies_are_unpacked()
{
    // 15 + 5 literals, then the last byte repeated 4 + 15 + 255 + 3 times.
    let mut block = vec![0xff, 5];
    block.extend(1..=20u8);
    block.extend([1, 0, 255, 3, 0x10, 9]);
    let mut expected: Vec<u8> = (1..=20).collect();
    expected.extend([20u8; 277]);
    expected.push(9);
    assert_eq!(decode(&block, expected.len()), Ok(expected));
}

#[test]
fn damaged_blocks_are_refused_with_the_reason()
{
    for (block, length, reason) in [
        (vec![0x40, b'a'], 4, "cut short"),
        (vec![0xf0, 255], 400, "cut short"),
        (vec![0x10, b'a', 1], 5, "cut short"),
        (vec![0x10, b'a', 2, 0], 5, "before the block"),
        (vec![0x10, b'a', 0, 0], 5, "before the block"),
        (vec![0x10, b'a', 1, 0], 4, "more than 4"),
        (vec![0x20, b'a', b'b'], 1, "more than 1"),
        (vec![0x20, b'a', b'b'], 3, "holds 2 bytes, expected 3"),
        (vec![0x10, b'a'], 4000, "cannot hold 4000"),
        (Vec::new(), 1, "cannot hold 1"),
    ]
    {
        let error = decode(&block, length).expect_err("damaged block");
        assert!(error.contains(reason), "{block:?}: {error}");
    }
}
