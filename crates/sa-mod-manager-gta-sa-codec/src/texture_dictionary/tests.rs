use super::*;

fn section(kind: u32, body: &[u8]) -> Vec<u8>
{
    let length = u32::try_from(body.len()).expect("a small section");
    return [&kind.to_le_bytes()[..], &length.to_le_bytes(), &0x1803_ffff_u32.to_le_bytes(), body].concat();
}

/// One texture as a dictionary holds it, of the platform `platform`.
fn native(platform: u32, name: &str, size: [u16; 2], format: [u8; 4], pixels: &[u8]) -> Vec<u8>
{
    let mut names = name.as_bytes().to_vec();
    names.resize(64, 0);
    let [width, height] = size;
    let texture = [
        &platform.to_le_bytes()[..],
        &0x1101_u32.to_le_bytes(),
        &names,
        &0x300_u32.to_le_bytes(),
        &format,
        &width.to_le_bytes(),
        &height.to_le_bytes(),
        &[16, 1, 4, 9],
        &u32::try_from(pixels.len()).expect("a small texture").to_le_bytes(),
        pixels,
    ]
    .concat();
    return section(RW_TEXTURE_NATIVE, &[section(RW_STRUCT, &texture), section(0x03, &[])].concat());
}

/// A dictionary with these Direct3D 9 textures.
pub(crate) fn dictionary(textures: &[(&str, [u16; 2], [u8; 4], &[u8])]) -> Vec<u8>
{
    return dictionary_of(textures.iter().map(|(name, size, format, pixels)| return native(PLATFORM_D3D9, name, *size, *format, pixels)).collect());
}

fn dictionary_of(natives: Vec<Vec<u8>>) -> Vec<u8>
{
    let [low, high] = u16::try_from(natives.len()).expect("a few textures").to_le_bytes();
    let body = [section(RW_STRUCT, &[low, high, 2, 0]), natives.concat(), section(0x03, &[])].concat();
    return section(RW_TEXTURE_DICTIONARY, &body);
}

/// Red in the upper half of a DXT1 block and see-through in the lower.
const HALF_RED: [u8; 8] = [0x00, 0xf8, 0x00, 0xf8, 0x00, 0x00, 0xff, 0xff];

#[test]
fn every_texture_is_read_by_its_name_and_in_its_format()
{
    let faint = [[0x7f; 8], HALF_RED].concat();
    let bytes = dictionary(&[
        ("radar_one", [4, 4], *b"DXT1", &HALF_RED),
        ("radar_two", [4, 4], *b"DXT3", &faint),
        ("radar_three", [1, 2], A8R8G8B8, &[1, 2, 3, 4, 5, 6, 7, 8]),
        ("radar_four", [1, 1], X8R8G8B8, &[1, 2, 3, 0]),
    ]);
    let textures = textures(&bytes).expect("a dictionary");
    let pixels = |name: &str| {
        let texture = textures.iter().find(|texture| return texture.name == name).expect("the texture is there");
        return texture.picture().expect("its pixels are read").rgba;
    };
    assert_eq!(pixels("radar_one"), [[255, 0, 0, 255].repeat(8), vec![0; 32]].concat());
    // The left pixel of a pair has the low half of a byte.
    assert!(pixels("radar_two").starts_with(&[255, 0, 0, 255, 255, 0, 0, 119]));
    assert_eq!(pixels("radar_three"), [3, 2, 1, 4, 7, 6, 5, 8]);
    assert_eq!(pixels("radar_four"), [3, 2, 1, 255]);
}

#[test]
fn a_texture_of_another_platform_is_passed_over_and_one_that_cannot_be_read_says_why()
{
    let bytes = dictionary_of(vec![
        native(8, "older", [4, 4], *b"DXT1", &HALF_RED),
        native(PLATFORM_D3D9, "strange", [4, 4], *b"DXT2", &HALF_RED),
        native(PLATFORM_D3D9, "number", [4, 4], [41, 0, 0, 0], &HALF_RED),
        native(PLATFORM_D3D9, "short", [8, 8], *b"DXT1", &HALF_RED),
        native(PLATFORM_D3D9, "plain", [8, 8], A8R8G8B8, &HALF_RED),
    ]);
    let textures = textures(&bytes).expect("a dictionary");
    let reasons: Vec<String> = textures.iter().map(|texture| return texture.picture().expect_err("refused").to_string()).collect();
    let [strange, number, short, plain] = reasons.as_slice() else
    {
        panic!("four textures of this platform: {reasons:?}");
    };
    assert!(strange.contains("`strange`") && strange.contains("`DXT2`"), "{strange}");
    assert!(number.contains("number 41"), "{number}");
    assert!(short.contains("truncated"), "{short}");
    assert!(plain.contains("cut short"), "{plain}");
}

#[test]
fn bytes_that_are_no_dictionary_are_none()
{
    let whole = dictionary(&[("radar_one", [4, 4], *b"DXT1", &HALF_RED)]);
    assert!(textures(&whole).is_some());
    assert_eq!(textures(&[]), None);
    for part in [whole.get(..40), whole.get(4..)]
    {
        assert_eq!(textures(part.expect("a part of the dictionary")), None);
    }
}
