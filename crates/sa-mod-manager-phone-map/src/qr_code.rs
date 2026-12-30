//! The address as squares that the camera of a phone reads.

use qrcodegen::{QrCode as Squares, QrCodeEcc};

/// The squares of a code, without the empty rim that it needs around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode
{
    side: usize,
    dark: Vec<bool>,
}

impl QrCode
{
    /// How many squares it has along each side.
    #[must_use]
    pub fn side(&self) -> usize
    {
        return self.side;
    }

    /// The dark squares, by column and row.
    pub fn dark_squares(&self) -> impl Iterator<Item = [usize; 2]> + '_
    {
        return self.dark.iter().enumerate().filter(|(_, is_dark)| return **is_dark).filter_map(|(place, _)| {
            return Some([place.checked_rem(self.side)?, place.checked_div(self.side)?]);
        });
    }
}

/// The code of a text; none for one that is too long.
#[must_use]
pub fn qr_code(text: &str) -> Option<QrCode>
{
    let squares = Squares::encode_text(text, QrCodeEcc::Medium).ok()?;
    let along = 0..squares.size();
    let dark = along.clone().flat_map(|row| return along.clone().map(move |column| return (column, row)));
    let dark = dark.map(|(column, row)| return squares.get_module(column, row)).collect();
    return Some(QrCode { side: usize::try_from(squares.size()).ok()?, dark });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_code_has_the_three_corners_that_a_camera_looks_for()
    {
        let code = qr_code("http://192.168.178.123:8430/abcdefghjkmn/").expect("a short text");
        let last = code.side() - 1;
        let is_dark = |column: usize, row: usize| return code.dark_squares().any(|square| return square == [column, row]);
        assert!(code.side() <= 33, "an address is short: {}", code.side());
        for [column, row] in [[0, 0], [last, 0], [0, last], [3, 3]]
        {
            assert!(is_dark(column, row), "{column}, {row}");
        }
        assert!(!is_dark(1, 1) && !is_dark(last - 1, 1));
        assert!(qr_code(&"x".repeat(5000)).is_none());
    }
}
