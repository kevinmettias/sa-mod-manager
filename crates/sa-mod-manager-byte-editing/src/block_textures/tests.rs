use super::*;
use crate::digest::{DigestKind, digests};

const SIDE: usize = 256;

/// The same bytes that the other decoder was given.
fn noise(length: usize) -> Vec<u8>
{
    let mut number = 99_u64;
    return (0..length).map(|_| {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        return number.to_le_bytes()[6];
    }).collect();
}

fn blocks(kind: BlockKind) -> Vec<u8>
{
    let mut bytes = noise(SIDE * SIDE / 16 * kind.bytes());
    if kind == BlockKind::Bc7
    {
        // Every way to build a block, one after the other: noise alone has the rare ones hardly ever.
        for (index, block) in bytes.chunks_exact_mut(16).enumerate()
        {
            let way = u32::try_from(index % 8).expect("small");
            block[0] = u8::try_from(((u32::from(block[0]) << (way + 1)) | (1 << way)) & 0xFF).expect("one byte");
        }
    }
    return bytes;
}

/// The checksums are those of the picture library Pillow 13 for the same bytes, dot for dot.
#[test]
fn every_kind_gives_what_another_decoder_gives()
{
    let every: fn(&Dot) -> Vec<u8> = |dot| return dot.to_vec();
    let one: fn(&Dot) -> Vec<u8> = |dot| return vec![dot[0]];
    let two: fn(&Dot) -> Vec<u8> = |dot| return vec![dot[0], dot[1]];
    for (kind, expected, parts) in [
        (BlockKind::Bc1, "81fd1b11", every), (BlockKind::Bc2, "a6257379", every), (BlockKind::Bc3, "0a9ac175", every), (BlockKind::Bc4, "987dcf2e", one),
        (BlockKind::Bc5, "3e9fda4c", two), (BlockKind::Bc7, "2063ac9d", every),
    ]
    {
        let dots = kind.dots(&blocks(kind), SIDE, SIDE).expect("enough bytes");
        let bytes: Vec<u8> = dots.iter().flat_map(parts).collect();
        let found = digests(&bytes, 0..u64::MAX, &[DigestKind::Crc32]).expect("read");
        assert_eq!(found[0].1, expected, "{kind:?}: {:02x?}", &bytes[..16]);
    }
}

#[test]
fn a_picture_whose_sides_are_no_multiple_of_four_is_cut_out_of_its_blocks()
{
    let bytes = blocks(BlockKind::Bc7);
    let whole = BlockKind::Bc7.dots(&bytes, 8, 8).expect("enough bytes");
    let cut = BlockKind::Bc7.dots(&bytes, 6, 5).expect("enough bytes");
    assert_eq!(cut.len(), 30);
    for (index, dot) in cut.iter().enumerate()
    {
        assert_eq!(*dot, whole[index / 6 * 8 + index % 6]);
    }
    assert_eq!(BlockKind::Bc7.dots(&bytes[..60], 8, 8), None, "too few bytes");
    assert_eq!(BlockKind::Bc7.dots(&[0; 16], 4, 4), Some(vec![[0; 4]; 16]), "a block that is built in no known way");
}

#[test]
fn a_flat_surface_points_straight_up()
{
    // Both values stand in the middle, so all of the length is left for the third.
    let block = [127, 127, 0, 0, 0, 0, 0, 0, 127, 127, 0, 0, 0, 0, 0, 0];
    let dot = BlockKind::Bc5.dots(&block, 4, 4).expect("one block")[0];
    assert_eq!((dot[0], dot[1]), (127, 127));
    assert!(dot[2] >= 254, "{dot:?}");
}
