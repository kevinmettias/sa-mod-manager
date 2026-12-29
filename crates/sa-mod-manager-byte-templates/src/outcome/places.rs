//! Which field each byte belongs to, to be asked for every byte that is on the screen.

use crate::field::Field;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A field by the number of the one it is in and its place among the children there.
#[derive(Clone, Copy, Debug)]
struct Seat
{
    parent: Option<u32>,
    index: u32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Places
{
    seats: Vec<Seat>,
    /// Where a stretch begins, and the field that all of it belongs to.
    stretches: Vec<(u64, Option<u32>)>,
}

/// A stretch of bytes that one field takes.
struct Span
{
    start: u64,
    end: u64,
    seat: u32,
}

impl Places
{
    pub fn of(fields: &[Field]) -> Self
    {
        let mut places = Self::default();
        let mut spans = Vec::new();
        places.seat(fields, None, &mut spans);
        places.lay_out(spans);
        return places;
    }

    fn seat(&mut self, fields: &[Field], parent: Option<u32>, spans: &mut Vec<Span>)
    {
        for (index, field) in fields.iter().enumerate()
        {
            let (Ok(seat), Ok(index)) = (u32::try_from(self.seats.len()), u32::try_from(index)) else
            {
                return;
            };
            self.seats.push(Seat { parent, index });
            if field.length > 0
            {
                spans.push(Span { start: field.at, end: field.at.saturating_add(field.length), seat });
            }
            self.seat(&field.children, Some(seat), spans);
        }
    }

    /// Goes through the places where a field begins or ends. Between two of them the
    /// shortest field that is open has all the bytes, and of two as short the inner one.
    fn lay_out(&mut self, mut spans: Vec<Span>)
    {
        spans.sort_by_key(|span| return span.start);
        let mut open: BinaryHeap<(Reverse<u64>, u32, u64)> = BinaryHeap::new();
        let mut waiting = spans.into_iter().peekable();
        while let Some(at) = next_change(&open, waiting.peek().map(|span| return span.start))
        {
            while let Some(span) = waiting.next_if(|span| return span.start <= at)
            {
                open.push((Reverse(span.end.saturating_sub(span.start)), span.seat, span.end));
            }
            while open.peek().is_some_and(|(_, _, end)| return *end <= at)
            {
                open.pop();
            }
            let seat = open.peek().map(|(_, seat, _)| return *seat);
            if self.stretches.last().is_none_or(|(_, last)| return *last != seat)
            {
                self.stretches.push((at, seat));
            }
        }
    }

    /// The places among their siblings of the fields that lead to the one at `at`.
    pub fn path_at(&self, at: u64) -> Vec<usize>
    {
        let after = self.stretches.partition_point(|(start, _)| return *start <= at);
        let mut seat = after.checked_sub(1).and_then(|index| return self.stretches.get(index)).and_then(|(_, seat)| return *seat);
        let mut path = Vec::new();
        while let Some(own) = seat.and_then(|seat| return self.seats.get(usize::try_from(seat).ok()?))
        {
            path.push(usize::try_from(own.index).unwrap_or(usize::MAX));
            seat = own.parent;
        }
        path.reverse();
        return path;
    }
}

/// The next place where another field may begin to have the bytes.
fn next_change(open: &BinaryHeap<(Reverse<u64>, u32, u64)>, start: Option<u64>) -> Option<u64>
{
    let end = open.peek().map(|(_, _, end)| return *end);
    return match (start, end)
    {
        (Some(start), Some(end)) => Some(start.min(end)),
        (start, end) => start.or(end),
    };
}
