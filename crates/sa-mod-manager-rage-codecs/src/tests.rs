//! Archives, the key search and pixel formats, on synthetic files.

use sha2::{Digest, Sha256};

use crate::archive_cipher::ArchiveCipher;
use crate::image_archive::{EntryRange, ImageArchive};
use crate::resource::ResourceReader;
use crate::test_files::{
    A8R8G8B8, MemoryFiles, TEST_KEY, TestTexture, dictionary, encrypt, executable, image_archive,
};
use crate::texture_dictionary::read_textures;
use crate::texture_pixels::{MapCanvas, Placement};
use crate::{CodecError, FileSource, MapImage};

fn cipher() -> Result<ArchiveCipher, CodecError>
{
    return Ok(ArchiveCipher::from_key(&TEST_KEY));
}

fn never() -> Result<ArchiveCipher, CodecError>
{
    panic!("a plain archive needs no key");
}

#[test]
fn every_byte_value_is_decrypted_and_a_short_tail_is_left_alone()
{
    // `encrypt` is the `aes` crate, which nothing here is made from.
    let plain: Vec<u8> =
        (0..64u8).flat_map(|row| (0..=255u8).map(move |byte| byte.wrapping_mul(row) ^ row)).collect();
    let mut bytes = plain.clone();
    encrypt(&mut bytes);
    assert_ne!(bytes, plain);
    bytes.extend_from_slice(b"short tail");

    ArchiveCipher::from_key(&TEST_KEY).decrypt(&mut bytes);

    assert_eq!(bytes.get(..plain.len()), Some(plain.as_slice()));
    assert_eq!(bytes.get(plain.len()..), Some(b"short tail".as_slice()));
}

#[test]
fn an_encrypted_archive_reads_like_a_plain_one()
{
    let entries = [
        ("First.sco", b"thirteen byte".to_vec()),
        ("tile.wtd", dictionary(&[TestTexture::solid("tile", 4, [1, 2, 3])])),
    ];
    let files = MemoryFiles::default()
        .with("plain.img", image_archive(&entries, false))
        .with("encrypted.img", image_archive(&entries, true));

    let plain = ImageArchive::open(&files, "plain.img", never).expect("plain archive");
    let encrypted = ImageArchive::open(&files, "encrypted.img", cipher).expect("encrypted archive");

    assert_eq!(plain, encrypted);
    let [(first, first_bytes), (tile, tile_bytes)] = &entries;
    for (name, bytes) in [(first, first_bytes), (tile, tile_bytes)]
    {
        let read = encrypted.read_entry(&files, "encrypted.img", name);
        assert_eq!(read.as_ref(), Ok(bytes), "{name}");
    }
}

#[test]
fn damaged_archives_are_refused()
{
    let archive = image_archive(&[("a.sco", vec![1; 10])], false);
    let mut wrong_version = archive.clone();
    *wrong_version.get_mut(4).expect("version byte") = 2;
    let mut outside = archive.clone();
    // The entry's sector number.
    *outside.get_mut(29).expect("sector byte") = 9;
    let files = MemoryFiles::default()
        .with("version.img", wrong_version)
        .with("outside.img", outside)
        .with("encrypted.img", image_archive(&[("a.sco", vec![1; 10])], true));

    let reason = |path: &str| {
        return ImageArchive::open(&files, path, || {
            return Ok(ArchiveCipher::from_key(&[7; 32]));
        })
        .expect_err("a damaged archive")
        .to_string();
    };

    assert_eq!(reason("version.img"), "read archive `version.img`: unsupported IMG version 2");
    assert_eq!(
        reason("outside.img"),
        "read archive `outside.img`: entry `a.sco` lies outside the archive"
    );
    assert_eq!(
        reason("encrypted.img"),
        "read archive `encrypted.img`: the header is not an IMG v3 header"
    );
    assert_eq!(reason("gone.img"), "read archive `gone.img`: the file is missing");
}

#[test]
fn the_key_is_found_in_the_executable_by_its_fingerprint()
{
    let fingerprint: [u8; 32] = Sha256::digest(TEST_KEY).into();
    let files = MemoryFiles::default()
        .with("game.exe", executable(&TEST_KEY))
        .with("other.exe", executable(&[9; 32]));
    let mut bytes = b"sixteen byte text and a tail".to_vec();
    let plain = bytes.clone();
    encrypt(&mut bytes);

    let found = ArchiveCipher::from_executable_with(&files, "game.exe", &fingerprint)
        .expect("the key is in the executable");
    found.decrypt(&mut bytes);

    assert_eq!(bytes, plain);
    for (executable, reason) in [
        ("other.exe", "`other.exe` does not hold the known archive key"),
        (
            "gone.exe",
            "`gone.exe` is missing, so the archive key cannot be read from it",
        ),
    ]
    {
        let error = ArchiveCipher::from_executable_with(&files, executable, &fingerprint)
            .err()
            .expect("no key");
        assert_eq!(error.to_string(), reason);
    }
}

/// Decode one texture into an image of its own size.
fn decode(texture: TestTexture) -> Result<MapImage, CodecError>
{
    let side = u32::from(texture.side);
    let files = MemoryFiles::default().with("t.wtd", dictionary(&[texture]));
    let length = files.file_len("t.wtd")?.unwrap_or(0);
    let range = EntryRange { offset: 0, length };
    let mut reader = ResourceReader::open(&files, "t.wtd", range)?;
    let textures = read_textures(&mut reader)?;
    let texture = textures.first().ok_or_else(|| CodecError::new("no texture"))?;
    let mut canvas = MapCanvas::new(side, side)?;
    canvas.place(&mut reader, texture, &Placement { origin: [0, 0], shift: [0, 0] })?;
    return canvas.into_image();
}

fn block_texture(format: [u8; 4], data: Vec<u8>) -> TestTexture
{
    let stride = if &format == b"DXT1" { 2 } else { 4 };
    return TestTexture { name: "t", side: 4, format, stride, data };
}

fn pixels(image: &MapImage) -> Vec<[u8; 4]>
{
    return image
        .rgba
        .chunks_exact(4)
        .map(|pixel| pixel.try_into().expect("four bytes"))
        .collect();
}

const RED_565: [u8; 2] = 0xF800u16.to_le_bytes();
const BLUE_565: [u8; 2] = 0x001Fu16.to_le_bytes();
/// Selectors 0, 1, 2, 3 in every row.
const EVERY_COLOR: [u8; 4] = [0b1110_0100; 4];

fn color_block(first: [u8; 2], second: [u8; 2]) -> Vec<u8>
{
    return [first.as_slice(), second.as_slice(), EVERY_COLOR.as_slice()].concat();
}

#[test]
fn dxt1_has_four_colors_or_three_and_transparent_black()
{
    let four = decode(block_texture(*b"DXT1", color_block(RED_565, BLUE_565))).expect("decode");
    let three = decode(block_texture(*b"DXT1", color_block(BLUE_565, RED_565))).expect("decode");

    assert_eq!(
        pixels(&four).get(..4),
        Some([[255, 0, 0, 255], [0, 0, 255, 255], [170, 0, 85, 255], [85, 0, 170, 255]].as_slice())
    );
    assert_eq!(
        pixels(&three).get(4..8),
        Some([[0, 0, 255, 255], [255, 0, 0, 255], [127, 0, 127, 255], [0, 0, 0, 255]].as_slice())
    );
}

#[test]
fn dxt3_and_dxt5_alpha_fades_to_the_black_background()
{
    // DXT3: alpha nibbles 15, 0, 8 and 15 in every row.
    let explicit = [[0x0F, 0xF8].repeat(4), color_block(BLUE_565, BLUE_565)].concat();
    // DXT5: alphas 255 and 0; the first two pixels take selectors 0 and 1, the
    // next two selector 2, which is six parts of 255 and one of 0.
    let ramp = [vec![255, 0, 0b1000_1000, 0b0000_0100, 0, 0, 0, 0], color_block(RED_565, RED_565)];

    let dxt3 = decode(block_texture(*b"DXT3", explicit)).expect("decode");
    let dxt5 = decode(block_texture(*b"DXT5", ramp.concat())).expect("decode");

    let blue = |value: u8| [0, 0, value, 255];
    let red = |value: u8| [value, 0, 0, 255];
    assert_eq!(
        pixels(&dxt3).get(..4),
        Some([blue(255), blue(0), blue(136), blue(255)].as_slice())
    );
    assert_eq!(
        pixels(&dxt5).get(..4),
        Some([red(255), red(0), red(218), red(218)].as_slice())
    );
}

#[test]
fn uncompressed_rows_follow_the_stride()
{
    let mut data = Vec::new();
    for row in 0..4u8
    {
        data.extend_from_slice(&[row, 20, 30, 255].repeat(4));
        data.extend_from_slice(&[99; 8]);
    }
    let texture =
        TestTexture { name: "t", side: 4, format: A8R8G8B8, stride: 24, data };

    let image = decode(texture).expect("decode");

    assert_eq!(pixels(&image).get(12), Some(&[30, 20, 3, 255]));
}

#[test]
fn a_resource_that_ends_early_is_refused()
{
    let mut bytes = dictionary(&[TestTexture::solid("map", 64, [4, 5, 6])]);
    bytes.truncate(bytes.len().div_ceil(2));
    let length = bytes.len() as u64;
    let files = MemoryFiles::default().with("t.wtd", bytes);

    let mut reader =
        ResourceReader::open(&files, "t.wtd", EntryRange { offset: 0, length }).expect("header");

    assert!(reader.skip_to(u64::from(u16::MAX)).is_err());
}
