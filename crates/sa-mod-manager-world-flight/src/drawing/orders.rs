//! What is to be drawn, in the order in which the least has to be changed on the graphics card
//! in between.
//!
//! A picture of a city has some ten thousand parts, and they are put in order for every
//! picture. They belong to some hundred kinds, which are known beforehand, so each part goes
//! straight to its place, and nothing has to be sorted.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::mesh::{Cover, Part};

/// How many numbers of four bytes an order has.
const NUMBERS: usize = 5;
pub(super) const ORDER_BYTES: usize = NUMBERS * 4;

/// What has to be the same for parts that are drawn with one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Kind
{
    pub(super) cover: Cover,
    pub(super) page: u32,
    pub(super) hall: u32,
}

/// A part as it is kept: its kind, and its triangles in the hall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KindOfPart
{
    kind: usize,
    first: u32,
    count: u32,
}

/// The kinds that there are, by their numbers. A number that is not used any more is given to
/// the next one.
#[derive(Default)]
pub(super) struct Kinds
{
    numbers: BTreeMap<Kind, usize>,
    /// How many numbers were given.
    given: usize,
    left: Vec<usize>,
}

impl Kinds
{
    pub(super) fn part(&mut self, part: &Part, hall: u32) -> KindOfPart
    {
        let kind = Kind { cover: part.cover, page: part.page, hall };
        let number = *self.numbers.entry(kind).or_insert_with(|| {
            return self.left.pop().unwrap_or_else(|| {
                self.given = self.given.saturating_add(1);
                return self.given.saturating_sub(1);
            });
        });
        return KindOfPart { kind: number, first: part.first, count: part.count };
    }

    /// A hall is gone, and nothing lies there any more.
    pub(super) fn close(&mut self, hall: u32)
    {
        let left = &mut self.left;
        self.numbers.retain(|kind, number| {
            if kind.hall == hall
            {
                left.push(*number);
            }
            return kind.hall != hall;
        });
    }
}

/// A body that is drawn: its first corner, its parts, and the things that look like it.
pub(super) struct Drawn<'a>
{
    pub(super) corner: i32,
    pub(super) parts: &'a [KindOfPart],
    pub(super) things: Range<u32>,
}

/// All that is drawn into one picture.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Orders
{
    /// As the graphics card reads them out of a list: how many corners, how many things, the
    /// first of the numbers, the first corner and the first thing.
    pub(super) orders: Vec<[u32; NUMBERS]>,
    /// Which of them are of one kind.
    pub(super) kinds: Vec<(Kind, Range<usize>)>,
}

impl Orders
{
    pub(super) fn of(kinds: &Kinds, drawn: &[Drawn<'_>]) -> Self
    {
        // How many there are of each kind, and then where the next one of a kind goes.
        let mut places = vec![0_usize; kinds.given];
        let parts = || return drawn.iter().flat_map(|body| return body.parts.iter().map(move |part| return (body, part)));
        for (_, part) in parts()
        {
            if let Some(count) = places.get_mut(part.kind)
            {
                *count = count.saturating_add(1);
            }
        }
        let mut found = Self::default();
        let mut all = 0_usize;
        for (kind, number) in &kinds.numbers
        {
            let Some(place) = places.get_mut(*number).filter(|count| return **count > 0) else
            {
                continue;
            };
            let first = all;
            all = all.saturating_add(*place);
            *place = first;
            found.kinds.push((*kind, first..all));
        }
        found.orders = vec![[0; NUMBERS]; all];
        for (body, part) in parts()
        {
            let Some(place) = places.get_mut(part.kind) else
            {
                continue;
            };
            if let Some(order) = found.orders.get_mut(*place)
            {
                // A corner before the first one is told in the same bits.
                *order = [part.count, body.things.end.saturating_sub(body.things.start), part.first, body.corner.cast_unsigned(), body.things.start];
            }
            *place = place.saturating_add(1);
        }
        return found;
    }

    pub(super) fn bytes(&self) -> Vec<u8>
    {
        return self.orders.as_flattened().iter().flat_map(|number| return number.to_le_bytes()).collect();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn part(cover: Cover, page: u32, first: u32) -> Part
    {
        return Part { cover, page, first, count: 3 };
    }

    #[test]
    fn parts_of_one_kind_come_after_each_other_and_solid_ones_first()
    {
        let mut kinds = Kinds::default();
        let lamp = [kinds.part(&part(Cover::Thin, 1, 0), 0), kinds.part(&part(Cover::Solid, 7, 3), 0)];
        let house = [kinds.part(&part(Cover::Solid, 2, 6), 0), kinds.part(&part(Cover::Solid, 7, 9), 0)];
        let far = [kinds.part(&part(Cover::Solid, 7, 0), 1)];
        let drawn = [
            Drawn { corner: 0, parts: &lamp, things: 0..5 },
            Drawn { corner: 40, parts: &house, things: 5..6 },
            Drawn { corner: -1, parts: &far, things: 6..8 },
        ];
        let orders = Orders::of(&kinds, &drawn);
        let found: Vec<_> = orders.kinds.iter().map(|(kind, those)| return (kind.cover, kind.page, kind.hall, those.clone())).collect();
        assert_eq!(found, [(Cover::Solid, 2, 0, 0..1), (Cover::Solid, 7, 0, 1..3), (Cover::Solid, 7, 1, 3..4), (Cover::Thin, 1, 0, 4..5)]);
        assert_eq!(orders.orders, [[3, 1, 6, 40, 5], [3, 5, 3, 0, 0], [3, 1, 9, 40, 5], [3, 2, 0, u32::MAX, 6], [3, 5, 0, 0, 0]]);
        assert_eq!(orders.bytes().len(), 5 * ORDER_BYTES);
        assert_eq!(Orders::of(&kinds, &[]), Orders::default());
    }

    #[test]
    fn the_number_of_a_kind_that_is_gone_is_given_again()
    {
        let mut kinds = Kinds::default();
        let first = kinds.part(&part(Cover::Solid, 1, 0), 0);
        let second = kinds.part(&part(Cover::Solid, 1, 0), 1);
        assert_ne!(first, second);
        assert_eq!(kinds.part(&part(Cover::Solid, 1, 0), 0), first);
        kinds.close(0);
        assert_eq!(kinds.part(&part(Cover::Holed, 4, 0), 2), first);
        assert_eq!(kinds.given, 2);
    }
}
