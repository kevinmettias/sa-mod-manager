//! The camera over the world. It looks at a place on the ground from a distance; the way it
//! looks and how far it leans are angles, so that turning keeps the place in the middle.

/// How far the picture opens from its lower to its upper edge, as an angle.
const OPENING: f32 = 0.70;
/// Straight down.
pub const LEAST_TILT: f32 = 0.0;
/// Nearly along the ground, with some sky above it.
pub const MOST_TILT: f32 = 1.45;
/// Nothing is drawn that is closer to the eye than this part of its distance to the place.
const NEAREST: f32 = 0.004;

type Place = [f32; 3];

/// The first number of a place grows to the east, the second to the north and the third
/// upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera
{
    /// The place in the middle of the picture.
    pub target: Place,
    pub distance: f32,
    /// The way it looks: 0 to the north, and growing clockwise.
    pub heading: f32,
    /// How far it leans: 0 looks straight down.
    pub tilt: f32,
    /// A place that has to be seen, with so many metres around it: what stands between it and
    /// the eye is cut open.
    pub open_to: Option<(Place, f32)>,
}

/// What a camera sees in a picture of some shape.
#[derive(Clone, Copy, Debug)]
pub struct Seen
{
    pub eye: Place,
    pub right: Place,
    pub up: Place,
    pub forward: Place,
    /// How far the picture reaches to the side and upwards, one step away from the eye.
    pub reach: [f32; 2],
    /// Where its middle lies from the way straight ahead, measured like the reach. Only a part
    /// of a picture has it somewhere else.
    pub(crate) aside: [f32; 2],
    pub(crate) nearest: f32,
}

impl Camera
{
    /// The one that shows so many metres from the lower to the upper edge when it looks
    /// straight down.
    #[must_use]
    pub fn above(target: Place, high: f32) -> Self
    {
        return Self { target, distance: high / 2.0 / (OPENING / 2.0).tan(), heading: 0.0, tilt: 0.0, open_to: None };
    }

    /// How many metres of flat ground it shows from the lower to the upper edge when it looks
    /// straight down.
    #[must_use]
    pub fn high(&self) -> f32
    {
        return self.distance * 2.0 * (OPENING / 2.0).tan();
    }

    /// `aspect` is the width of the picture for each of its height.
    #[must_use]
    pub fn seen(&self, aspect: f32) -> Seen
    {
        let ((side, ahead), (lean, down)) = (self.heading.sin_cos(), self.tilt.sin_cos());
        let forward = [side * lean, ahead * lean, -down];
        let high = (OPENING / 2.0).tan();
        return Seen {
            eye: plus(self.target, forward, -self.distance),
            right: [ahead, -side, 0.0],
            up: [side * down, ahead * down, lean],
            forward,
            reach: [high * aspect, high],
            aside: [0.0; 2],
            nearest: (self.distance * NEAREST).max(0.05),
        };
    }

    /// A part of the way to another camera, the short way round.
    #[must_use]
    pub fn toward(&self, other: &Self, part: f32) -> Self
    {
        let between = |one: f32, two: f32| return one + (two - one) * part;
        let [[a, b, c], [p, q, r]] = [self.target, other.target];
        let turn = (other.heading - self.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        return Self {
            target: [between(a, p), between(b, q), between(c, r)],
            // The same share nearer at every step looks even.
            distance: self.distance * (other.distance / self.distance).powf(part),
            heading: self.heading + turn * part,
            tilt: between(self.tilt, other.tilt),
            open_to: other.open_to,
        };
    }

    /// Whether nobody would tell this one from the other.
    #[must_use]
    pub fn is_as(&self, other: &Self) -> bool
    {
        let away = minus(self.target, other.target);
        return along(away, away).sqrt() < self.distance * 5e-4
            && (self.distance / other.distance - 1.0).abs() < 1e-3
            && (self.heading - other.heading).sin().abs() < 1e-3
            && (self.heading - other.heading).cos() > 0.0
            && (self.tilt - other.tilt).abs() < 1e-3
            && self.open_to == other.open_to;
    }
}

impl Seen
{
    /// The same look for a part of the picture alone, from its upper left to its lower right
    /// corner, 0 to 1 on both axes. It may go beyond the edges.
    #[must_use]
    pub(crate) fn part(&self, [left, top]: [f32; 2], [right, bottom]: [f32; 2]) -> Self
    {
        let ([wide, high], [aside, above]) = (self.reach, self.aside);
        return Self {
            aside: [aside + (left + right - 1.0) * wide, above + (1.0 - top - bottom) * high],
            reach: [wide * (right - left), high * (bottom - top)],
            ..*self
        };
    }

    /// The direction to the middle of the picture, one step deep.
    #[must_use]
    pub(crate) fn to_middle(&self) -> Place
    {
        return plus(plus(self.forward, self.right, self.aside[0]), self.up, self.aside[1]);
    }

    /// Where a place lies on the picture, 0 to 1 from its upper left corner, and how far away
    /// it is. `None` for one behind the eye.
    #[must_use]
    pub fn on_picture(&self, place: Place) -> Option<([f32; 2], f32)>
    {
        let away = minus(place, self.eye);
        let depth = along(away, self.forward);
        if depth <= self.nearest
        {
            return None;
        }
        let ([wide, high], [aside, above]) = (self.reach, self.aside);
        let (x, y) = ((along(away, self.right) / depth - aside) / wide, (along(away, self.up) / depth - above) / high);
        return Some(([0.5 + x / 2.0, 0.5 - y / 2.0], depth));
    }

    /// The direction from the eye through a point of the picture, one step deep.
    #[must_use]
    pub fn through(&self, [x, y]: [f32; 2]) -> Place
    {
        let [wide, high] = self.reach;
        return plus(plus(self.to_middle(), self.right, (x * 2.0 - 1.0) * wide), self.up, (1.0 - y * 2.0) * high);
    }

    /// Where the look through a point of the picture meets the flat ground of this height.
    #[must_use]
    pub fn on_level(&self, at: [f32; 2], height: f32) -> Option<Place>
    {
        let way = self.through(at);
        let steps = (height - self.eye[2]) / way[2];
        return (way[2].abs() > 1e-6 && steps > 0.0).then(|| return plus(self.eye, way, steps));
    }

    /// Whether some of a ball can be in the picture.
    #[must_use]
    pub fn holds(&self, middle: Place, reach: f32) -> bool
    {
        let away = minus(middle, self.eye);
        let depth = along(away, self.forward);
        // How far the ball may be beyond an edge that opens so much.
        let beyond = |edge: f32| return reach * (1.0 + edge * edge).sqrt();
        let is_within = |place: f32, middle: f32, opening: f32| {
            let (first, last) = (middle - opening, middle + opening);
            return place >= depth * first - beyond(first) && place <= depth * last + beyond(last);
        };
        let ([wide, high], [aside, above]) = (self.reach, self.aside);
        return depth > self.nearest - reach && is_within(along(away, self.right), aside, wide) && is_within(along(away, self.up), above, high);
    }

    /// The columns of the matrix that brings a place onto the picture. What is nearest gets
    /// the depth 1 and what is endlessly far away 0, which keeps far things apart.
    pub(crate) fn matrix(&self) -> [[f32; 4]; 4]
    {
        let ([wide, high], [aside, above]) = (self.reach, self.aside);
        let row = |way: Place, size: f32| {
            let [x, y, z] = way.map(|number| return number / size);
            return [x, y, z, -along(way, self.eye) / size];
        };
        let (across, upwards) = (plus(self.right, self.forward, -aside), plus(self.up, self.forward, -above));
        return columns([row(across, wide), row(upwards, high), [0.0, 0.0, 0.0, self.nearest], row(self.forward, 1.0)]);
    }
}

/// A matrix by its columns, as the graphics card wants it, from its rows.
pub(crate) fn columns([first, second, third, fourth]: [[f32; 4]; 4]) -> [[f32; 4]; 4]
{
    let ([a, b, c, d], [e, f, g, h], [i, j, k, l], [m, n, o, p]) = (first, second, third, fourth);
    return [[a, e, i, m], [b, f, j, n], [c, g, k, o], [d, h, l, p]];
}

pub(crate) fn along([a, b, c]: Place, [x, y, z]: Place) -> f32
{
    return a * x + b * y + c * z;
}

pub(crate) fn plus([a, b, c]: Place, [x, y, z]: Place, times: f32) -> Place
{
    return [a + x * times, b + y * times, c + z * times];
}

pub(crate) fn minus(one: Place, other: Place) -> Place
{
    return plus(one, other, -1.0);
}

/// The direction that is upright on two others.
pub(crate) fn across([a, b, c]: Place, [x, y, z]: Place) -> Place
{
    return [b * z - c * y, c * x - a * z, a * y - b * x];
}

/// The same direction, one long. `None` for one that leads nowhere.
pub(crate) fn straight(way: Place) -> Option<Place>
{
    let length = along(way, way).sqrt();
    return (length > 1e-12).then(|| return way.map(|number| return number / length));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn is_near(one: [f32; 2], other: [f32; 2]) -> bool
    {
        return (one[0] - other[0]).abs() < 1e-3 && (one[1] - other[1]).abs() < 1e-3;
    }

    #[test]
    fn from_straight_above_north_is_up_and_so_many_metres_fill_the_picture()
    {
        let camera = Camera::above([100.0, 200.0, 10.0], 400.0);
        assert!((camera.high() - 400.0).abs() < 0.01);
        let seen = camera.seen(2.0);
        let at = |x: f32, y: f32| return seen.on_picture([x, y, 10.0]).expect("it is in front").0;
        assert!(is_near(at(100.0, 200.0), [0.5, 0.5]));
        assert!(is_near(at(100.0, 400.0), [0.5, 0.0]), "north is up");
        assert!(is_near(at(500.0, 200.0), [1.0, 0.5]), "east is right, and it is twice as wide");
    }

    #[test]
    fn it_turns_around_the_place_in_the_middle()
    {
        let mut camera = Camera::above([0.0, 0.0, 0.0], 400.0);
        (camera.heading, camera.tilt) = (std::f32::consts::FRAC_PI_2, 1.0);
        let seen = camera.seen(1.0);
        let at = |place: [f32; 3]| return seen.on_picture(place).expect("it is in front").0;
        assert!(is_near(at([0.0; 3]), [0.5, 0.5]));
        assert!(at([50.0, 0.0, 0.0])[1] < 0.5, "it looks to the east, so what lies there is further up");
        assert!(at([0.0, -50.0, 0.0])[0] > 0.5, "south is to the right then");
        assert!(at([0.0, 0.0, 30.0])[1] < 0.5, "a tower stands upwards");
        assert!(seen.on_picture([-900.0, 0.0, 0.0]).is_none(), "that is behind the eye");
    }

    #[test]
    fn the_look_through_a_point_meets_the_ground_where_that_point_shows_it()
    {
        let camera = Camera { target: [10.0, 20.0, 5.0], distance: 300.0, heading: 0.7, tilt: 0.9, open_to: None };
        let seen = camera.seen(1.6);
        for point in [[0.5, 0.5], [0.2, 0.9], [0.8, 0.4]]
        {
            let ground = seen.on_level(point, 5.0).expect("the ground is there");
            assert!((ground[2] - 5.0).abs() < 0.01);
            assert!(is_near(seen.on_picture(ground).expect("in front").0, point));
        }
        let level = Camera { tilt: MOST_TILT, ..camera }.seen(1.6);
        assert!(level.on_level([0.5, 0.0], 5.0).is_none(), "above the horizon there is only sky");
    }

    #[test]
    fn a_ball_is_left_out_only_when_nothing_of_it_can_be_seen()
    {
        let seen = Camera { target: [0.0; 3], distance: 100.0, heading: 0.0, tilt: 0.8, open_to: None }.seen(1.0);
        assert!(seen.holds([0.0; 3], 1.0));
        assert!(seen.holds([200.0, 0.0, 0.0], 190.0) && !seen.holds([200.0, 0.0, 0.0], 5.0));
        assert!(!seen.holds([0.0, -400.0, 0.0], 5.0), "behind the eye");
    }

    #[test]
    fn the_matrix_puts_places_where_the_camera_sees_them()
    {
        let seen = Camera { target: [1.0, 2.0, 3.0], distance: 50.0, heading: 2.0, tilt: 0.6, open_to: None }.seen(1.5);
        let place = [7.0, -4.0, 9.0];
        let [first, second, third, fourth] = seen.matrix();
        let sum = |row: usize| {
            let part = |column: [f32; 4]| return column.get(row).copied().unwrap_or_default();
            return part(first) * place[0] + part(second) * place[1] + part(third) * place[2] + part(fourth);
        };
        let ([x, y], depth) = seen.on_picture(place).expect("in front");
        assert!((sum(3) - depth).abs() < 0.01);
        assert!(is_near([0.5 + sum(0) / sum(3) / 2.0, 0.5 - sum(1) / sum(3) / 2.0], [x, y]));
        assert!((sum(2) / sum(3) - seen.nearest / depth).abs() < 1e-5);
    }

    #[test]
    fn a_part_of_a_picture_shows_what_the_whole_one_shows_there()
    {
        let seen = Camera { target: [1.0, 2.0, 3.0], distance: 50.0, heading: 2.0, tilt: 0.6, open_to: None }.seen(1.5);
        let part = seen.part([0.5, 0.25], [1.0, 0.5]);
        let place = plus(seen.eye, seen.through([0.625, 0.3]), 40.0);
        let ([x, y], depth) = part.on_picture(place).expect("in front");
        assert!(is_near([x, y], [0.25, 0.2]) && (depth - 40.0).abs() < 0.01);
        let (one, other) = (part.through([0.25, 0.2]), seen.through([0.625, 0.3]));
        assert!(one.iter().zip(other).all(|(one, other)| return (one - other).abs() < 1e-5));
        let [first, _, third, fourth] = part.matrix();
        assert!(((first[0] * place[0] + part.matrix()[1][0] * place[1] + third[0] * place[2] + fourth[0]) / depth - (x * 2.0 - 1.0)).abs() < 1e-3);
        assert!(part.holds(place, 0.5) && !seen.part([0.0, 0.25], [0.5, 0.5]).holds(place, 0.5), "each part has its own things");
        assert!(seen.part([0.0, 0.25], [0.5, 0.5]).holds(place, 30.0), "a large one reaches into both");
    }

    #[test]
    fn it_goes_the_short_way_round()
    {
        let one = Camera { target: [0.0; 3], distance: 100.0, heading: 0.1, tilt: 0.0, open_to: None };
        let other = Camera { heading: std::f32::consts::TAU - 0.1, distance: 400.0, ..one };
        let half = one.toward(&other, 0.5);
        assert!(half.heading.abs() < 0.001 && (half.distance - 200.0).abs() < 0.1);
        assert!(one.toward(&other, 1.0).is_as(&other) && !one.is_as(&other));
    }
}
