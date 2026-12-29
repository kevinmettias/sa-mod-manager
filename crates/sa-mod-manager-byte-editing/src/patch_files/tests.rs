use super::*;

fn old() -> Vec<u8>
{
    return (0..3_000_u32).flat_map(|number| return number.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
}

fn changed(change: impl Fn(&mut Vec<u8>)) -> Vec<u8>
{
    let mut bytes = old();
    change(&mut bytes);
    return bytes;
}

#[test]
fn every_kind_of_patch_makes_the_new_file_out_of_the_old_one()
{
    let new = changed(|bytes| {
        bytes[5] ^= 0xFF;
        bytes[9_000..9_040].fill(0x90);
    });
    for kind in PatchKind::ALL
    {
        let patch = create(kind, &old(), &new, "game.exe").expect("a patch");
        assert_eq!(PatchKind::of(&patch), Some(kind));
        assert!(patch.len() < 1_000, "{} holds what is new and no more: {}", kind.id(), patch.len());
        assert_eq!(apply(&old(), &patch).expect("a patch"), new);
    }
}

#[test]
fn a_file_that_grows_or_shrinks_is_made_too()
{
    let longer = changed(|bytes| bytes.extend(b"and more"));
    let shorter = changed(|bytes| bytes.truncate(100));
    let moved = changed(|bytes| {
        bytes.splice(700..700, *b"put in");
        bytes.drain(2_000..2_500);
    });
    for new in [&longer, &shorter, &moved]
    {
        for kind in [PatchKind::Ips, PatchKind::Ips32, PatchKind::Bps, PatchKind::Vcdiff]
        {
            let patch = create(kind, &old(), new, "").expect("a patch");
            assert_eq!(&apply(&old(), &patch).expect("a patch"), new, "{}", kind.id());
        }
        assert!(create(PatchKind::Listed, &old(), new, "").expect_err("the length").contains("longer or shorter"));
    }
    let patch = create(PatchKind::Bps, &old(), &moved, "").expect("bps");
    assert!(patch.len() < 100, "bps says that something moved: {}", patch.len());
}

#[test]
fn a_patch_for_another_file_is_refused()
{
    let new = changed(|bytes| bytes[5] ^= 0xFF);
    let another = changed(|bytes| bytes[5] = 0x33);
    for kind in [PatchKind::Bps, PatchKind::Listed]
    {
        let patch = create(kind, &old(), &new, "").expect("a patch");
        assert!(apply(&another, &patch).is_err(), "{}", kind.id());
    }
    let listed = create(PatchKind::Listed, &old(), &new, "").expect("listed");
    assert_eq!(apply(&new, &listed).expect("already done"), new);
}

#[test]
fn a_damaged_patch_is_refused()
{
    let new = changed(|bytes| bytes[5] ^= 0xFF);
    for kind in [PatchKind::Ips, PatchKind::Bps]
    {
        let patch = create(kind, &old(), &new, "").expect("a patch");
        for length in 5..patch.len()
        {
            assert!(apply(&old(), &patch[..length]).is_err(), "{} {length}", kind.id());
        }
    }
    assert!(apply(&old(), b"no patch").expect_err("unknown").contains("no patch"));
    assert!(apply(&old(), b">x\nnonsense").expect_err("a line").contains("line 2"));
}

#[test]
fn ips_repeats_one_byte_and_reads_what_others_wrote()
{
    let patch = b"PATCH\0\0\x02\0\0\0\x05\xAA\0\0\x00\0\x01\x07EOF";
    assert_eq!(apply(&[1, 2, 3], patch), Ok(vec![7, 2, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA]));
    let far = Changes { writes: vec![Write { at: 0x0100_0000, before: None, bytes: vec![1] }], length: None };
    assert!(ips::write(&far, PatchKind::Ips).expect_err("too far").contains("ips32"));
    assert!(ips::write(&far, PatchKind::Ips32).is_ok());
}
