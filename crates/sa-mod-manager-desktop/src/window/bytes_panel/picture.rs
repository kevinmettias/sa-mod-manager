//! The bytes of the open file as a picture, made anew when the bytes or the way they are meant change.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use crate::byte_editing::pixels::{PixelKind, likely_picture};
use crate::byte_editing::source::ByteSource;
use super::BytesPanelState;

/// A picture of more bytes takes too long to be made while somebody waits.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
/// The graphics card takes no larger side everywhere.
const MOST_ROWS: usize = 8192;
pub(crate) const WIDEST_PICTURE: usize = 4096;
const USUAL_WIDTH: usize = 256;

/// What a picture was made of. Another one is made as soon as any of it is different.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MadeOf
{
    from: u64,
    end: u64,
    changes: usize,
    kind: PixelKind,
    width: usize,
}

/// The picture of the page and how it is made.
pub(crate) struct PictureOfFile
{
    pub(crate) kind: PixelKind,
    pub(crate) width: usize,
    /// Where it begins and ends. An empty stretch stands for the whole file.
    pub(crate) range: std::ops::Range<u64>,
    /// How large a dot is on the screen.
    pub(crate) zoom: f32,
    /// A width was looked for, and none stands out.
    pub(crate) has_no_width: bool,
    made: Option<(MadeOf, TextureHandle)>,
}

impl Default for PictureOfFile
{
    fn default() -> Self
    {
        return Self { kind: PixelKind::default(), width: USUAL_WIDTH, range: 0..0, zoom: 1.0, has_no_width: false, made: None };
    }
}

impl BytesPanelState
{
    /// The stretch of the file that the picture shows.
    pub(crate) fn pictured(&self) -> std::ops::Range<u64>
    {
        let end = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        let range = &self.picture.range;
        let (from, to) = if range.is_empty() { (0, end) } else { (range.start.min(end), range.end.min(end)) };
        let row = u64::try_from(self.picture.kind.row_bytes(self.picture.width)).unwrap_or(u64::MAX);
        let most = row.saturating_mul(u64::try_from(MOST_ROWS).unwrap_or(u64::MAX)).min(MOST_BYTES);
        return from..to.min(from.saturating_add(most));
    }

    fn pictured_bytes(&self) -> Vec<u8>
    {
        let range = self.pictured();
        let length = usize::try_from(range.end.saturating_sub(range.start)).unwrap_or(0);
        return self.open.as_ref().map(|open| return open.file.document.bytes_up_to(range.start, length)).unwrap_or_default();
    }

    /// Show what is marked, or the whole file when it is one byte.
    pub(crate) fn picture_marked(&mut self)
    {
        self.picture.range = if self.cursor == self.anchor { 0..0 } else { self.marked() };
    }

    /// Begin the picture at another byte. It ends where it did.
    pub(crate) fn begin_picture_at(&mut self, from: u64)
    {
        let end = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        let to = if self.picture.range.is_empty() { end } else { self.picture.range.end };
        self.picture.range = from.min(to.saturating_sub(1))..to;
    }

    /// Take the width at which the rows fit together. Says whether there is one.
    pub(crate) fn find_picture_width(&mut self) -> bool
    {
        let found = likely_picture(&self.pictured_bytes(), self.picture.kind);
        if let Some(likely) = found
        {
            (self.picture.kind, self.picture.width) = (likely.kind, likely.width);
        }
        return found.is_some();
    }

    /// The picture, ready to be drawn. Nothing when there are no bytes.
    pub(crate) fn picture_of_bytes(&mut self, context: &egui::Context) -> Option<TextureHandle>
    {
        let range = self.pictured();
        let changes = self.open.as_ref().map_or(0, |open| return open.file.document.undo_labels().count());
        let (kind, width) = (self.picture.kind, self.picture.width.clamp(1, WIDEST_PICTURE));
        let of = MadeOf { from: range.start, end: range.end, changes, kind, width };
        if let Some((_, texture)) = self.picture.made.as_ref().filter(|(own, _)| return *own == of)
        {
            return Some(texture.clone());
        }
        let dots = kind.dots(&self.pictured_bytes(), width);
        let height = dots.len().checked_div(width).filter(|height| return *height > 0)?;
        let image = ColorImage::from_rgba_unmultiplied([width, height], dots.as_flattened());
        let texture = context.load_texture("bytes_picture", image, TextureOptions::NEAREST);
        self.picture.made = Some((of, texture.clone()));
        return Some(texture);
    }

    /// Go to the byte that a dot of the picture is made of.
    pub(crate) fn go_to_dot(&mut self, column: usize, row: usize)
    {
        let into = self.picture.kind.byte_of(self.picture.width, column, row);
        let range = self.pictured();
        let at = range.start.saturating_add(u64::try_from(into).unwrap_or(u64::MAX));
        if at < range.end
        {
            self.go_to(at, u64::try_from(self.picture.kind.bits().div_ceil(8)).unwrap_or(1));
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    #[test]
    fn a_picture_follows_the_bytes_and_leads_back_to_them()
    {
        let path = test_fixture_root("bytes-picture").join("some.raw");
        let bytes: Vec<u8> = (0..40_u8).flat_map(|row| return (0..50_u8).map(move |column| return column.saturating_mul(4).saturating_add(row))).collect();
        std::fs::write(&path, &bytes).expect("the file");
        let context = egui::Context::default();
        let mut panel = BytesPanelState::default();
        assert!(panel.picture_of_bytes(&context).is_none(), "no file is open");
        panel.open(&path).expect("opened");
        assert!(panel.find_picture_width());
        assert_eq!(panel.picture.width, 50);
        let first = panel.picture_of_bytes(&context).expect("a picture");
        assert_eq!(first.size(), [50, 40]);
        assert_eq!(panel.picture_of_bytes(&context).expect("a picture").id(), first.id(), "the same bytes are not drawn again");
        panel.go_to_dot(3, 2);
        assert_eq!(panel.marked(), 103..104);
        panel.type_byte(0xFF).expect("typed");
        assert_ne!(panel.picture_of_bytes(&context).expect("a picture").id(), first.id());
        panel.begin_picture_at(50);
        assert_eq!(panel.picture_of_bytes(&context).expect("a picture").size(), [50, 39]);
        panel.go_to_dot(0, 0);
        assert_eq!(panel.cursor, 50);
        panel.go_to(100, 100);
        panel.picture_marked();
        assert_eq!(panel.picture_of_bytes(&context).expect("a picture").size(), [50, 2]);
        panel.go_to_dot(0, 1);
        assert_eq!(panel.cursor, 150);
        panel.go_to_dot(0, 9);
        assert_eq!(panel.cursor, 150, "there is no such row");
    }
}
