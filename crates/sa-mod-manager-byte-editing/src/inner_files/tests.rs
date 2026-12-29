use super::*;
use miniz_oxide::deflate::{compress_to_vec, compress_to_vec_zlib};

fn put(into: &mut [u8], at: usize, bytes: &[u8])
{
    into[at..at + bytes.len()].copy_from_slice(bytes);
}

/// A picture with one part of `size` bytes, which look like nothing.
fn png(size: u32) -> Vec<u8>
{
    let part = |kind: &[u8; 4], bytes: &[u8]| return [&u32::try_from(bytes.len()).expect("small").to_be_bytes()[..], kind, bytes, &[0; 4]].concat();
    let head = [&640u32.to_be_bytes()[..], &480u32.to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
    let dots = vec![0x5A; usize::try_from(size).expect("small")];
    return [&b"\x89PNG\r\n\x1A\n"[..], &part(b"IHDR", &head), &part(b"IDAT", &dots), &part(b"IEND", b"")].concat();
}

fn wav() -> Vec<u8>
{
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
    file.extend(44100u32.to_le_bytes());
    file.resize(300, 1);
    put(&mut file, 4, &292u32.to_le_bytes());
    return file;
}

fn texture() -> Vec<u8>
{
    // 64 × 32 in blocks of 8 bytes: 1024, 256, 64, 16, 8, 8 and 8 for the steps down to one dot.
    let mut file = vec![0; 128 + 1024 + 256 + 64 + 16 + 8 + 8 + 8];
    put(&mut file, 0, b"DDS ");
    for (at, number) in [(4, 124u32), (12, 32), (16, 64), (28, 7), (76, 32), (80, 4)]
    {
        put(&mut file, at, &number.to_le_bytes());
    }
    put(&mut file, 84, b"DXT1");
    return file;
}

fn found(bytes: &[u8]) -> Vec<InnerFile>
{
    return inner_files(&bytes, &InnerSearch { range: 0..u64::MAX, goes_inside: false, limit: 100 }, &|_| return true);
}

/// The files behind each other with something in between, and where each stands.
fn together(files: &[&[u8]]) -> (Vec<u8>, Vec<(u64, u64)>)
{
    let mut whole = b"a file of a game".to_vec();
    let mut places = Vec::new();
    for file in files
    {
        places.push((whole.len() as u64, file.len() as u64));
        whole.extend_from_slice(file);
        whole.extend_from_slice(&[0xEE; 7]);
    }
    return (whole, places);
}

#[test]
fn pictures_sounds_and_textures_are_found_with_their_length()
{
    let (whole, places) = together(&[&png(5000), &wav(), &texture()]);
    let found = found(&whole);
    assert_eq!(found.iter().map(|file| return (file.at, file.length)).collect::<Vec<_>>(), places);
    let told: Vec<(&str, &str)> = found.iter().map(|file| return (file.ending, file.note.as_str())).collect();
    assert_eq!(told, [("png", "640 × 480"), ("wav", "44100 Hz, stereo"), ("dds", "64 × 32, DXT1")]);
    let mut taken = Vec::new();
    assert_eq!(take_out(&whole, &found[0], true, &mut taken), Ok(places[0].1));
    assert_eq!(taken, png(5000));
}

#[test]
fn a_packed_part_is_found_and_unpacked()
{
    // Longer than what is unpacked at once, and what is in it begins like a picture.
    let inside = [png(90_000), (0..200_000u32).flat_map(|number| return number.wrapping_mul(number).to_le_bytes()).collect()].concat();
    let text = b"<vehicle name=\"infernus\"/>\n".repeat(5);
    let mut gzip = vec![0x1F, 0x8B, 8, 8, 0, 0, 0, 0, 0, 3];
    gzip.extend(b"cars.xml\0");
    gzip.extend(compress_to_vec(&text, 6));
    gzip.extend([1, 2, 3, 4]);
    gzip.extend(u32::try_from(text.len()).expect("small").to_le_bytes());
    let (whole, places) = together(&[&compress_to_vec_zlib(&inside, 6), &gzip]);
    let found = found(&whole);
    assert_eq!(found.iter().map(|file| return (file.at, file.length)).collect::<Vec<_>>(), places);
    let packed: Vec<(u64, &str)> = found.iter().filter_map(|file| return file.packed).map(|packed| return (packed.length, packed.ending)).collect();
    assert_eq!(packed, [(inside.len() as u64, "png"), (text.len() as u64, "xml")]);
    assert_eq!(found[1].note, "cars.xml");
    for (file, expected) in found.iter().zip([&inside, &text])
    {
        let mut taken = Vec::new();
        assert_eq!(take_out(&whole, file, true, &mut taken), Ok(expected.len() as u64));
        assert!(taken == *expected, "{file:?}");
    }
    let mut as_it_is = Vec::new();
    take_out(&whole, &found[1], false, &mut as_it_is).expect("taken out");
    assert_eq!(as_it_is, gzip);
}

#[test]
fn an_archive_is_one_file_unless_its_inside_is_asked_for()
{
    let picture = png(40);
    let name = b"a.png";
    let size = u32::try_from(picture.len()).expect("small").to_le_bytes();
    let mut local = b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    local.extend([&size[..], &size, &[5, 0, 0, 0], name, &picture].concat());
    let mut entry = vec![0; 46 + 5];
    put(&mut entry, 0, b"PK\x01\x02");
    put(&mut entry, 28, &[5]);
    put(&mut entry, 46, name);
    let mut end = vec![0; 22];
    put(&mut end, 0, b"PK\x05\x06");
    let (whole, places) = together(&[&[local.as_slice(), &entry, &end].concat()]);
    let outside = found(&whole);
    assert_eq!((outside.len(), outside[0].at, outside[0].length, outside[0].note.as_str()), (1, places[0].0, places[0].1, "1 files"));
    let inside = inner_files(&whole, &InnerSearch { range: 0..u64::MAX, goes_inside: true, limit: 100 }, &|_| return true);
    assert_eq!(inside.iter().map(|file| return file.ending).collect::<Vec<_>>(), ["zip", "png"]);
}

#[test]
fn what_only_begins_like_a_file_is_none()
{
    let mut cut = png(500);
    cut.truncate(400);
    let mut bad_sum = compress_to_vec_zlib(&[7; 400], 6);
    let last = bad_sum.len() - 1;
    bad_sum[last] ^= 1;
    for bytes in [&b"xxBM and MZ and RIFF, PK\x03\x04 and OggS"[..], &[0; 4096], &[0x78, 0x9C, 1, 2, 3, 4, 5], &[b"x", cut.as_slice()].concat(), &[b"x", bad_sum.as_slice()].concat()]
    {
        assert_eq!(found(bytes), [], "{:x?}", &bytes[..bytes.len().min(12)]);
    }
}

#[test]
fn the_file_itself_is_not_in_the_list_but_what_it_has_inside()
{
    // A sound that has a picture behind it, and one in it.
    let mut sound = wav();
    sound.resize(300, 1);
    put(&mut sound, 100, &png(40));
    assert_eq!(found(&sound).iter().map(|file| return (file.at, file.ending)).collect::<Vec<_>>(), [(100, "png")]);
    let behind = [sound.as_slice(), &png(10)].concat();
    assert_eq!(found(&behind).iter().map(|file| return (file.at, file.ending)).collect::<Vec<_>>(), [(0, "wav"), (100, "png"), (300, "png")]);
}

#[test]
fn a_file_over_the_border_of_two_looks_is_found_and_the_search_can_be_ended()
{
    let mut whole = vec![0xEE; WINDOW - 3];
    whole.extend(png(100));
    whole.extend(vec![0xEE; WINDOW]);
    let files = found(&whole);
    assert_eq!(files.iter().map(|file| return file.at).collect::<Vec<_>>(), [(WINDOW - 3) as u64]);
    let search = InnerSearch { range: 0..u64::MAX, goes_inside: false, limit: 100 };
    assert_eq!(inner_files(&whole, &search, &|at| return at > 0), []);
}

/// This very program, which a system can read: it says itself how long it is.
#[cfg(windows)]
#[test]
fn a_real_program_is_as_long_as_it_says()
{
    let own = std::fs::read(std::env::current_exe().expect("this program")).expect("its file");
    let whole = [&b"in front"[..], &own].concat();
    let files = inner_files(&whole, &InnerSearch { range: 0..9, goes_inside: false, limit: 1 }, &|_| return true);
    // The end of the range is where a file has to end as well, so nothing is found in so short a one.
    assert_eq!(files, []);
    let files = inner_files(&whole, &InnerSearch { range: 0..u64::MAX, goes_inside: false, limit: 1 }, &|_| return true);
    assert_eq!((files[0].at, files[0].ending, files[0].length), (8, "exe", own.len() as u64));
}

#[test]
fn a_texture_that_is_not_packed_gives_its_dots()
{
    let mut file = vec![0; 128 + 4 * 2];
    put(&mut file, 0, b"DDS ");
    // Two dots side by side: 32 bits for each, red in the third byte, and no bits for how much they cover.
    for (at, number) in [(4, 124u32), (12, 1), (16, 2), (28, 1), (76, 32), (80, 0x40), (88, 32), (92, 0xFF_0000)]
    {
        put(&mut file, at, &number.to_le_bytes());
    }
    put(&mut file, 128, &[3, 2, 1, 0, 30, 20, 10, 0]);
    assert_eq!(plain_texture(&file), Some((2, 1, vec![[1, 2, 3, 255], [10, 20, 30, 255]])));
    put(&mut file, 104, &0xFF00_0000u32.to_le_bytes());
    assert_eq!(plain_texture(&file).map(|(_, _, dots)| return dots[0][3]), Some(0));
    assert_eq!(plain_texture(&texture()), None, "a packed one");
    assert_eq!(plain_texture(&file[..130]), None, "a cut one");
}
