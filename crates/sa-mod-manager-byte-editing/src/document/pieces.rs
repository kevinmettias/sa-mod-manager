//! The list of pieces a document is made of.

use std::ops::Range;

/// What a piece is a stretch of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin
{
    Original,
    Typed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Piece
{
    pub(super) origin: Origin,
    pub(super) start: u64,
    pub(super) length: u64,
}

impl Piece
{
    /// The part of this piece that lies in `range`, counted from its own start.
    fn cut(self, range: Range<u64>) -> Option<Self>
    {
        let end = range.end.min(self.length);
        let length = end.checked_sub(range.start).filter(|length| return *length > 0)?;
        return Some(Self { origin: self.origin, start: self.start.saturating_add(range.start), length });
    }

    fn continues(self, before: Self) -> bool
    {
        return self.origin == before.origin && before.start.saturating_add(before.length) == self.start;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Pieces
{
    list: Vec<Piece>,
    length: u64,
}

impl Pieces
{
    pub(super) fn whole(length: u64) -> Self
    {
        let mut pieces = Self::default();
        pieces.push(Piece { origin: Origin::Original, start: 0, length });
        return pieces;
    }

    pub(super) fn length(&self) -> u64
    {
        return self.length;
    }

    fn push(&mut self, piece: Piece)
    {
        if piece.length == 0
        {
            return;
        }
        self.length = self.length.saturating_add(piece.length);
        match self.list.last_mut().filter(|last| return piece.continues(**last))
        {
            Some(last) => last.length = last.length.saturating_add(piece.length),
            None => self.list.push(piece),
        }
    }

    /// Every piece with the place where it begins.
    pub(super) fn placed(&self) -> impl Iterator<Item = (u64, Piece)>
    {
        let mut next = 0_u64;
        return self.list.iter().map(move |piece| {
            let at = next;
            next = next.saturating_add(piece.length);
            return (at, *piece);
        });
    }

    /// What of the pieces lies in `range`.
    pub(super) fn within(&self, range: Range<u64>) -> impl Iterator<Item = Piece>
    {
        return self.placed().filter_map(move |(at, piece)| {
            return piece.cut(range.start.saturating_sub(at)..range.end.saturating_sub(at));
        });
    }

    /// Put `piece` where `range` was.
    pub(super) fn replace(&mut self, range: Range<u64>, piece: Piece)
    {
        let mut replaced = Self::default();
        for kept in self.within(0..range.start)
        {
            replaced.push(kept);
        }
        replaced.push(piece);
        for kept in self.within(range.end..self.length)
        {
            replaced.push(kept);
        }
        *self = replaced;
    }
}
