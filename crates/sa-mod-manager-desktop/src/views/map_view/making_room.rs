//! Marks that lie half over each other make room: each goes a little aside, so that both
//! can be seen and clicked. None goes farther than its own size, and closer up, where they
//! no longer touch, every one stands on its place.

use eframe::egui::{self, Pos2, Vec2, pos2, vec2};
use std::collections::{BTreeSet, HashMap};

/// How far apart the middles of two marks are wanted, in parts of their radius. Their
/// edges may touch.
const APART: f32 = 1.9;

/// The same from the edge of a bubble.
const BESIDE_BUBBLE: f32 = 0.95;

/// How far a mark goes aside at most, in parts of its radius.
const MOST_ASIDE: f32 = 0.85;

/// How often everybody looks round again after the others moved.
const ROUNDS: usize = 5;

/// How fast a mark goes aside: the larger, the sooner. Nearer than this, in points, it
/// has arrived.
const EASE_SPEED: f32 = 16.0;
const ARRIVED: f32 = 0.2;

/// How far aside the marks go, on the screen, by where they belong on the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Asides(HashMap<[u32; 2], Vec2>);

impl Asides
{
    /// `marks` are places on the picture with the points on the screen where they would be
    /// drawn with `radius`, and `bubbles` are points with a radius of their own, which stay.
    pub(super) fn of(marks: &[(Pos2, Pos2)], radius: f32, bubbles: &[(Pos2, f32)]) -> Self
    {
        let most = radius * MOST_ASIDE;
        let wanted = radius * APART;
        let pairs = close_pairs(marks, wanted + most + most);
        let crowded: Vec<(usize, Pos2, f32)> = marks
            .iter()
            .enumerate()
            .flat_map(|(index, (_, point))| {
                let near = bubbles.iter().map(move |(middle, bubble)| return (index, *middle, bubble + radius * BESIDE_BUBBLE));
                return near.filter(move |(_, middle, wanted)| return point.distance(*middle) < wanted + most);
            })
            .collect();
        let mut asides = vec![Vec2::ZERO; marks.len()];
        for _ in 0..ROUNDS
        {
            let now: Vec<Pos2> = marks.iter().zip(&asides).map(|((_, point), aside)| return shifted(*point, *aside)).collect();
            let mut push = |index: usize, away: Vec2, far: f32| {
                if let Some(aside) = asides.get_mut(index)
                {
                    *aside = no_longer(vec2(aside.x + away.x * far, aside.y + away.y * far), most);
                }
            };
            for (one, other) in &pairs
            {
                let Some((first, second)) = now.get(*one).zip(now.get(*other)) else
                {
                    continue;
                };
                let (away, lack) = away_from(*second, *first, wanted);
                push(*one, away, lack / 2.0);
                push(*other, away, -lack / 2.0);
            }
            for (index, middle, wanted) in &crowded
            {
                if let Some(point) = now.get(*index)
                {
                    let (away, lack) = away_from(*middle, *point, *wanted);
                    push(*index, away, lack);
                }
            }
        }
        let moved = marks.iter().zip(asides).filter(|(_, aside)| return *aside != Vec2::ZERO);
        return Self(moved.map(|((place, _), aside)| return (key(*place), aside)).collect());
    }

    /// One mark goes as far aside as this, whatever its size.
    pub(super) fn put(&mut self, place: Pos2, aside: Vec2)
    {
        if aside != Vec2::ZERO
        {
            self.0.insert(key(place), aside);
        }
    }

    /// The same on the way there from where the marks were a frame ago, on this picture. `id`
    /// tells one map from another that shows the same.
    pub(super) fn eased(self, context: &egui::Context, (id, picture): (egui::Id, usize)) -> Self
    {
        let before = context.data(|data| return data.get_temp::<(usize, Self)>(id)).filter(|(of, _)| return *of == picture);
        let shown = match before
        {
            Some((_, before)) if context.style().animation_time > 0.0 =>
            {
                let part = 1.0 - (-EASE_SPEED * context.input(|input| return input.stable_dt.min(0.1))).exp();
                self.after(&before, part)
            }
            _ => self.clone(),
        };
        if shown != self
        {
            context.request_repaint();
        }
        context.data_mut(|data| return data.insert_temp(id, (picture, shown.clone())));
        return shown;
    }

    /// This `part` of the way from `before`.
    fn after(&self, before: &Self, part: f32) -> Self
    {
        let of = |asides: &Self, key: &[u32; 2]| return asides.0.get(key).copied().unwrap_or(Vec2::ZERO);
        let all: BTreeSet<[u32; 2]> = self.0.keys().chain(before.0.keys()).copied().collect();
        let moved = all.into_iter().map(|key| {
            let (from, to) = (of(before, &key), of(self, &key));
            let left = vec2(to.x - from.x, to.y - from.y);
            return (key, if left.length() < ARRIVED { to } else { vec2(from.x + left.x * part, from.y + left.y * part) });
        });
        return Self(moved.filter(|(_, aside)| return *aside != Vec2::ZERO).collect());
    }

    /// The `point` on the screen of the mark that belongs to this place of the picture,
    /// as far aside as it goes.
    pub(super) fn aside(&self, place: Pos2, point: Pos2) -> Pos2
    {
        return self.0.get(&key(place)).map_or(point, |aside| return shifted(point, *aside));
    }
}

/// In how many directions room is looked for around the player.
const DIRECTIONS: u8 = 16;

/// How far a mark that reaches so far from its `point` goes aside to stand beside the one of
/// the `players` that it would lie on, and there where it covers the least of `others`. Each
/// of them is a point with its own reach.
pub(super) fn beside_the_player((point, reach): (Pos2, f32), players: &[(Pos2, f32)], others: &[(Pos2, f32)]) -> Vec2
{
    let Some((player, own)) = players.iter().find(|(player, own)| return player.distance(point) < own + reach) else
    {
        return Vec2::ZERO;
    };
    let (straight, _) = away_from(*player, point, 0.0);
    let around = (0..DIRECTIONS).map(|step| return Vec2::angled(std::f32::consts::TAU * f32::from(step) / f32::from(DIRECTIONS)));
    let places = std::iter::once(straight).chain(around).map(|way| return shifted(*player, vec2(way.x * (own + reach), way.y * (own + reach))));
    let hidden = |place: Pos2| {
        let over = others.iter().chain(players).map(|(other, size)| return (size + reach - other.distance(place) - 0.01).max(0.0));
        // Of places that are as good, the one nearest to where the mark belongs.
        return over.sum::<f32>() + place.distance(point) * 0.05;
    };
    let best = places.min_by(|one, other| return hidden(*one).total_cmp(&hidden(*other)));
    return best.map_or(Vec2::ZERO, |best| return vec2(best.x - point.x, best.y - point.y));
}

fn shifted(point: Pos2, by: Vec2) -> Pos2
{
    return pos2(point.x + by.x, point.y + by.y);
}

fn key(place: Pos2) -> [u32; 2]
{
    return [place.x.to_bits(), place.y.to_bits()];
}

/// The marks that are closer to each other than `reach`, each pair once.
fn close_pairs(marks: &[(Pos2, Pos2)], reach: f32) -> Vec<(usize, usize)>
{
    let mut along: Vec<(usize, Pos2)> = marks.iter().enumerate().map(|(index, (_, point))| return (index, *point)).collect();
    along.sort_by(|(_, one), (_, other)| return one.x.total_cmp(&other.x));
    let mut pairs = Vec::new();
    let mut rest = along.as_slice();
    while let Some(((index, point), after)) = rest.split_first()
    {
        let beside = after.iter().take_while(|(_, other)| return other.x - point.x < reach);
        let near = beside.filter(|(_, other)| return point.distance(*other) < reach);
        pairs.extend(near.map(|(other, _)| return (*index.min(other), *index.max(other))));
        rest = after;
    }
    return pairs;
}

/// Which way leads from `other` to `point`, and how much is missing until they are
/// `wanted` apart. What lies on the very same point goes to the left.
fn away_from(other: Pos2, point: Pos2, wanted: f32) -> (Vec2, f32)
{
    let far = other.distance(point);
    let away = if far > 0.01 { vec2((point.x - other.x) / far, (point.y - other.y) / far) } else { vec2(-1.0, 0.0) };
    return (away, (wanted - far).max(0.0));
}

fn no_longer(way: Vec2, most: f32) -> Vec2
{
    let long = way.length();
    return if long > most { vec2(way.x * most / long, way.y * most / long) } else { way };
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Marks at these points of a screen on which the picture is 1000 points wide.
    fn moved(points: &[Pos2], bubbles: &[(Pos2, f32)]) -> Vec<Pos2>
    {
        let marks: Vec<(Pos2, Pos2)> = points.iter().map(|point| return (pos2(point.x / 1000.0, point.y / 1000.0), *point)).collect();
        let asides = Asides::of(&marks, 10.0, bubbles);
        return marks.iter().map(|(place, point)| return asides.aside(*place, *point)).collect();
    }

    #[test]
    fn two_that_lie_over_each_other_go_apart_alike_and_no_farther_than_their_size()
    {
        let near = [pos2(100.0, 100.0), pos2(106.0, 100.0)];
        let [one, other] = moved(&near, &[])[..] else { panic!("two marks") };
        assert!(one.distance(other) > 18.0, "{one:?} {other:?}");
        assert!((one.x - 100.0 + other.x - 106.0).abs() < 0.01 && one.y.to_bits() == other.y.to_bits(), "{one:?} {other:?}");
        for (at, home) in [one, other].iter().zip(near)
        {
            assert!(at.distance(home) <= 8.51, "{at:?}");
        }
        assert_eq!(moved(&[pos2(100.0, 100.0), pos2(130.0, 100.0)], &[]), [pos2(100.0, 100.0), pos2(130.0, 100.0)], "they do not touch");
    }

    #[test]
    fn a_mark_goes_out_from_under_a_bubble_which_stays()
    {
        let bubble = (pos2(100.0, 100.0), 20.0);
        let [mark] = moved(&[pos2(100.0, 124.0)], &[bubble])[..] else { panic!("one mark") };
        assert!((mark.y - 129.5).abs() < 0.1 && (mark.x - 100.0).abs() < 0.01, "{mark:?}");
    }

    #[test]
    fn a_mark_on_the_player_goes_beside_them_where_there_is_room()
    {
        let player = [(pos2(100.0, 100.0), 9.0)];
        let stands = |point: Pos2, others: &[(Pos2, f32)]| return shifted(point, beside_the_player((point, 20.0), &player, others));
        assert_eq!(stands(pos2(140.0, 100.0), &[]), pos2(140.0, 100.0), "it is clear of them");
        let beside = stands(pos2(104.0, 100.0), &[]);
        assert!((beside.x - 129.0).abs() < 0.01 && (beside.y - 100.0).abs() < 0.01, "{beside:?} is not straight on");
        let elsewhere = stands(pos2(104.0, 100.0), &[(pos2(135.0, 100.0), 18.0)]);
        assert!(elsewhere.distance(pos2(135.0, 100.0)) >= 37.9, "{elsewhere:?} is under a bubble");
        assert!((elsewhere.distance(pos2(100.0, 100.0)) - 29.0).abs() < 0.01);
    }

    #[test]
    fn a_mark_glides_aside_and_arrives()
    {
        let marks = [(pos2(0.1, 0.1), pos2(100.0, 100.0)), (pos2(0.106, 0.1), pos2(106.0, 100.0))];
        let wanted = Asides::of(&marks, 10.0, &[]);
        let context = egui::Context::default();
        let shown = |wanted: &Asides| {
            let mut shown = Asides::default();
            let _ = context.run(egui::RawInput::default(), |context| shown = wanted.clone().eased(context, (egui::Id::new("a map"), 1)));
            return shown;
        };
        assert_eq!(shown(&Asides::default()), Asides::default());
        let first = shown(&wanted);
        assert!(first != wanted && first != Asides::default(), "it is on its way: {first:?}");
        for _ in 0..60
        {
            let _ = shown(&wanted);
        }
        assert_eq!(shown(&wanted), wanted);
        for _ in 0..60
        {
            let _ = shown(&Asides::default());
        }
        assert_eq!(shown(&Asides::default()), Asides::default(), "and back again");
    }

    #[test]
    fn closer_up_they_come_to_their_places_without_a_jump()
    {
        let aside = |apart: f32| {
            let [one, _] = moved(&[pos2(100.0, 100.0), pos2(100.0 + apart, 100.0)], &[])[..] else { panic!("two marks") };
            return 100.0 - one.x;
        };
        let steps: Vec<f32> = (2_u8..=25).map(|step| return aside(f32::from(step))).collect();
        assert!(steps.is_sorted_by(|one, next| return one >= next), "{steps:?}");
        assert!(steps.windows(2).all(|two| return matches!(two, [one, next] if one - next < 1.6)), "{steps:?}");
        assert!(steps.last().is_some_and(|last| return *last == 0.0));
    }
}
