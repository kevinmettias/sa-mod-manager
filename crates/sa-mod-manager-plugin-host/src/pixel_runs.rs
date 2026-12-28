//! Pictures with each run of pixels of one colour written once, for the disk. The map of a
//! game is mostly sea and land of few colours: that of a whole city takes six megabytes
//! this way and a hundred and fifty as it is, and is unpacked faster than a disk reads it.

/// The bytes of a pixel, and of a run: how many there are, and the pixel.
const PIXEL: usize = 4;
const RUN: usize = 1 + PIXEL;

/// The runs of a picture. None for bytes that are no whole pixels, and for a picture that
/// would not become smaller.
pub(crate) fn packed(pixels: &[u8]) -> Option<Vec<u8>>
{
    let (pixels, rest) = pixels.as_chunks::<PIXEL>();
    if !rest.is_empty()
    {
        return None;
    }
    let mut runs = Vec::new();
    for same in pixels.chunk_by(|one, other| return one == other)
    {
        for part in same.chunks(usize::from(u8::MAX))
        {
            runs.push(u8::try_from(part.len()).ok()?);
            runs.extend_from_slice(part.first()?);
        }
        if runs.len() >= pixels.as_flattened().len()
        {
            return None;
        }
    }
    return Some(runs);
}

/// The picture again, which has this many bytes; none when the runs are of another one.
pub(crate) fn unpacked(runs: &[u8], len: usize) -> Option<Vec<u8>>
{
    let (runs, rest) = runs.as_chunks::<RUN>();
    let pixels: usize = runs.iter().map(|[count, ..]| return usize::from(*count)).sum();
    if !rest.is_empty() || pixels.checked_mul(PIXEL) != Some(len)
    {
        return None;
    }
    let mut picture = Vec::with_capacity(pixels);
    for [count, pixel @ ..] in runs
    {
        picture.extend(std::iter::repeat_n(*pixel, usize::from(*count)));
    }
    return Some(picture.into_flattened());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_picture_comes_back_as_it_was()
    {
        let sea = [[10, 20, 30, 255]; 700].as_flattened().to_vec();
        let coast = [sea.as_slice(), &[1, 2, 3, 4, 1, 2, 3, 4, 9, 9, 9, 9], &sea].concat();
        for picture in [sea, coast]
        {
            let runs = packed(&picture).expect("few colours take less");
            assert!(runs.len() < 50, "{}", runs.len());
            assert_eq!(unpacked(&runs, picture.len()), Some(picture));
        }
        assert_eq!(unpacked(&[], 0), Some(Vec::new()));
    }

    #[test]
    fn a_picture_of_many_colours_stays_as_it_is_and_wrong_runs_are_refused()
    {
        let noise: Vec<u8> = (0..=255).collect();
        assert_eq!(packed(&noise), None);
        assert_eq!(packed(&[1, 2, 3]), None, "no whole pixel");
        assert_eq!(unpacked(&[2, 1, 1, 1, 1], 4), None, "one pixel too many");
        assert_eq!(unpacked(&[1, 1, 1, 1], 4), None, "no whole run");
    }
}
