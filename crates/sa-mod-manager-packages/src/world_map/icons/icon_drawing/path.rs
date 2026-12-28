//! The outlines of an icon as text, in the way of a path in SVG, as straight pieces.

use super::coverage::Contour;

/// Into how many straight pieces a curve goes. A whole icon is 16 long.
const PIECES: u8 = 14;

/// The numbers and letters of a path.
enum Word
{
    Letter(char),
    Number(f32),
}

fn words(text: &str) -> Result<Vec<Word>, String>
{
    let mut spaced = String::with_capacity(text.len().saturating_mul(2));
    for letter in text.chars()
    {
        if letter.is_ascii_alphabetic()
        {
            spaced.extend([' ', letter, ' ']);
        }
        else
        {
            spaced.push(if letter == ',' { ' ' } else { letter });
        }
    }
    return spaced
        .split_whitespace()
        .map(|word| {
            if let Some(letter) = word.chars().next().filter(char::is_ascii_alphabetic)
            {
                return Ok(Word::Letter(letter));
            }
            let number = word.parse::<f32>().ok().filter(|number| return number.is_finite());
            return number.map(Word::Number).ok_or_else(|| return format!("a path with `{word}`"));
        })
        .collect();
}

/// The point of a curve at `share` of its way: between each two points on, until one is left.
fn along(points: &[[f32; 2]], share: f32) -> [f32; 2]
{
    let mut points = points.to_vec();
    while points.len() > 1
    {
        points = points.array_windows().map(|[from, to]| return [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share]).collect();
    }
    return points.first().copied().unwrap_or_default();
}

/// The outlines of a path. One that `Z` closes ends where it began.
pub(super) fn contours_of(text: &str) -> Result<Vec<Contour>, String>
{
    let mut contours: Vec<Contour> = Vec::new();
    let mut words = words(text)?.into_iter().peekable();
    while let Some(word) = words.next()
    {
        let Word::Letter(letter) = word else
        {
            return Err(format!("the path `{text}`, which has a number without a letter before it"));
        };
        let mut numbers = Vec::new();
        while let Some(Word::Number(number)) = words.next_if(|word| return matches!(word, Word::Number(_)))
        {
            numbers.push(number);
        }
        let wrong = || return format!("the path `{text}`, which `{letter}` breaks off");
        if letter == 'M'
        {
            let [across, down] = numbers.as_slice().try_into().map_err(|_| return wrong())?;
            contours.push(vec![[across, down]]);
            continue;
        }
        let contour = contours.last_mut().ok_or_else(wrong)?;
        let mut at = contour.last().copied().ok_or_else(wrong)?;
        // How many numbers one step has.
        let step = match letter
        {
            'Z' if numbers.is_empty() =>
            {
                contour.extend(contour.first().copied());
                continue;
            }
            'H' | 'V' => 1,
            'L' => 2,
            'Q' => 4,
            'C' => 6,
            _ => return Err(wrong()),
        };
        if numbers.is_empty() || numbers.len().checked_rem(step) != Some(0)
        {
            return Err(wrong());
        }
        for step in numbers.chunks_exact(step)
        {
            let points: Vec<[f32; 2]> = match (letter, step)
            {
                ('H', [across]) => vec![[*across, at[1]]],
                ('V', [down]) => vec![[at[0], *down]],
                _ => step.as_chunks().0.to_vec(),
            };
            let to = points.last().copied().unwrap_or(at);
            if points.len() > 1
            {
                let curve: Vec<[f32; 2]> = std::iter::once(at).chain(points).collect();
                contour.extend((1..PIECES).map(|piece| return along(&curve, f32::from(piece) / f32::from(PIECES))));
            }
            contour.push(to);
            at = to;
        }
    }
    return if contours.is_empty() { Err("an empty path".to_string()) } else { Ok(contours) };
}
