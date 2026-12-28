//! Where a name stands on the map: in the middle of its place, or as near to it as
//! what lies there leaves room, on one line or on two.

use eframe::egui::{self, Align2, Pos2, Rect, Vec2, pos2, vec2};

/// The room two names keep between each other.
const NAME_ROOM: f32 = 14.0;

/// The room a name keeps from a mark.
const MARK_ROOM: f32 = 2.0;

/// What is empty over and under the letters of a line, by how high the line is.
const EMPTY_EDGE: f32 = 0.12;

/// The room a name keeps from the edge of the map and from a plate.
const PLATE_ROOM: f32 = 6.0;

/// How far a name may go up or down out of the way, in lines, and to the sides,
/// in its own widths.
const STEPS_DOWN: [f32; 17] =
    [0.0, -0.4, 0.4, -0.8, 0.8, -1.2, 1.2, -1.6, 1.6, -2.0, 2.0, -2.4, 2.4, -3.0, 3.0, -3.6, 3.6];
const STEPS_ASIDE: [f32; 13] = [0.0, -0.12, 0.12, -0.25, 0.25, -0.37, 0.37, -0.5, 0.5, -0.65, 0.65, -0.8, 0.8];

/// How far from its middle a district still counts as the same place, by its
/// own size.
const NAME_REACH: f32 = 0.4;

/// What speaks against a place for a name. To go as far aside as the district is
/// large costs this much.
const NEARNESS: f32 = 0.25;
/// To be covered whole. A hidden letter is worse than any way aside.
const COVERED: f32 = 4.0;
/// To lie whole on what stays readable under it: a line, or a place that is done.
const LAID_OVER: f32 = 1.0;
/// To leave the place where the name stood before. Without it a name would hop
/// to and fro between two that are as good.
const LEAVING: f32 = 0.05;

/// What lies on the map where a name would go.
#[derive(Default)]
pub(super) struct Obstacles
{
    /// Markers may cover a little of a name.
    pub(super) marks: Vec<Rect>,
    /// Buttons, legends and other words on plates cover nothing of it.
    pub(super) plates: Vec<Rect>,
    /// What a name may lie on, and rather does not.
    pub(super) faint: Vec<Rect>,
}

/// How much of `area` the marks cover, about.
pub(super) fn covered_share(area: Rect, covered: &[Rect]) -> f32
{
    let shared = covered.iter().map(|mark| return mark.intersect(area)).filter(|part| return part.is_positive());
    return shared.map(|part| return part.area()).sum::<f32>() / area.area().max(1.0);
}

/// One way to write a name.
#[derive(Clone, Copy, Debug)]
pub(super) struct Form
{
    pub(super) size: Vec2,
    /// How high one of its lines is.
    pub(super) line: f32,
    /// What speaks against it, as for a place.
    pub(super) cost: f32,
}

/// Where a name was put: in which form, and so many steps from the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stand
{
    pub(super) form: usize,
    aside: usize,
    down: usize,
}

/// A name that has its place on the screen.
#[derive(Clone, Copy, Debug)]
pub(super) struct Found
{
    pub(super) stand: Stand,
    /// The middle of the district, or the nearest to it where the name is whole.
    pub(super) middle: Pos2,
    pub(super) area: Rect,
}

/// A district that wants its name on the screen.
pub(super) struct NamedPlace<'f>
{
    pub(super) canvas: Rect,
    pub(super) middle: Pos2,
    pub(super) size: Vec2,
    /// The ways to write the name.
    pub(super) forms: &'f [Form],
    /// The part of the name that marks may cover at the most.
    pub(super) most_covered: f32,
    /// Where it stood in the last frame.
    pub(super) earlier: Option<Stand>,
}

impl NamedPlace<'_>
{
    /// Where the name stands best: in the middle, or as near to it as marks leave
    /// room, and whole on the canvas. A district whose middle is under another
    /// name has none: it is a part of the place that is named there.
    pub(super) fn find(&self, taken: &[Rect], obstacles: &Obstacles) -> Option<Found>
    {
        // A little less than what it slides along with, which is not exact.
        let whole = self.canvas.shrink(PLATE_ROOM - 1.0);
        let is_under_plate = |area: Rect| return obstacles.plates.iter().any(|plate| return plate.intersects(area.expand(PLATE_ROOM)));
        let is_free = |area: Rect| return !taken.iter().any(|other| return other.intersects(area.expand(NAME_ROOM)));
        let mut best: Option<(f32, Found)> = None;
        for (number, form) in self.forms.iter().enumerate()
        {
            let middle = whole_on(self.canvas, self.middle, form.size);
            if !is_free(Align2::CENTER_CENTER.anchor_size(middle, form.size))
            {
                continue;
            }
            let reach = Rect::from_center_size(middle, self.reach_of(form));
            let near = |all: &[Rect]| return all.iter().filter(|one| return one.intersects(reach)).copied().collect::<Vec<Rect>>();
            let (marks, faint) = (near(&obstacles.marks), near(&obstacles.faint));
            for (stand, away) in steps(number, form)
            {
                let share = vec2(away.x.abs() / self.size.x.max(1.0), away.y.abs() / self.size.y.max(1.0));
                let kept = if self.earlier == Some(stand) { LEAVING } else { 0.0 };
                let cost = form.cost + (share.x + share.y) * NEARNESS - kept;
                let is_better = |cost: f32| return best.is_none_or(|(least, _)| return cost < least);
                if share.max_elem() > NAME_REACH || !is_better(cost)
                {
                    continue;
                }
                let area = Align2::CENTER_CENTER.anchor_size(pos2(middle.x + away.x, middle.y + away.y), form.size);
                if !whole.contains_rect(area) || !is_free(area) || is_under_plate(area)
                {
                    continue;
                }
                let letters = area.shrink2(vec2(0.0, form.line * EMPTY_EDGE));
                let covered = covered_share(letters.expand(MARK_ROOM), &marks);
                let cost = cost + covered * COVERED + covered_share(letters, &faint) * LAID_OVER;
                if covered <= self.most_covered && is_better(cost)
                {
                    best = Some((cost, Found { stand, middle, area }));
                }
            }
        }
        return best.map(|(_, found)| return found);
    }

    /// How large the part of the screen is that the name can reach.
    fn reach_of(&self, form: &Form) -> Vec2
    {
        let along = |size: f32, letters: f32| return size * NAME_REACH * 2.0 + letters + MARK_ROOM * 2.0;
        return vec2(along(self.size.x, form.size.x), along(self.size.y, form.size.y));
    }
}

/// The places to try for a form, each with how far it is from the middle.
fn steps(number: usize, form: &Form) -> impl Iterator<Item = (Stand, Vec2)>
{
    let form = *form;
    return STEPS_ASIDE.into_iter().enumerate().flat_map(move |(aside, by_width)| {
        return STEPS_DOWN.into_iter().enumerate().map(move |(down, by_line)| {
            return (Stand { form: number, aside, down }, vec2(by_width * form.size.x, by_line * form.line));
        });
    });
}

/// The middle of a name that is whole on the canvas: near an edge it slides
/// along with the map, and is not cut off.
fn whole_on(canvas: Rect, middle: Pos2, letters: Vec2) -> Pos2
{
    let room = canvas.shrink(PLATE_ROOM).shrink2(vec2(letters.x / 2.0, letters.y / 2.0));
    // A canvas narrower than the name has no such place, and gets no name.
    let along = |middle: f32, room: egui::Rangef| return if room.min <= room.max { room.clamp(middle) } else { middle };
    return pos2(along(middle.x, room.x_range()), along(middle.y, room.y_range()));
}

/// A word of so few letters does not end a line: it belongs to the next one.
const SHORT_WORD: usize = 3;
/// The part of its length that a name is at the most on two lines. With less
/// gained it stays on one.
const BROKEN_SHARE: f32 = 0.7;

/// A name on two lines, as even as its words allow.
pub(super) fn in_two_lines(name: &str) -> Option<[&str; 2]>
{
    let length = |text: &str| return text.chars().count();
    let breaks = name.match_indices(' ').filter_map(|(at, space)| {
        return Some([name.get(..at)?, name.get(at.checked_add(space.len())?..)?]);
    });
    let (longer, lines) = breaks
        .map(|[upper, lower]| {
            let last = upper.rsplit(' ').next().unwrap_or_default();
            let is_torn = (1..=SHORT_WORD).contains(&last.chars().filter(|letter| return letter.is_alphabetic()).count());
            return ((is_torn, length(upper).max(length(lower))), [upper, lower]);
        })
        .min_by_key(|(unevenness, _)| return *unevenness)
        .map(|((_, longer), lines)| return (longer, lines))?;
    // cast: allow the length of a name
    return (longer as f32 <= length(name) as f32 * BROKEN_SHARE).then_some(lines);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };
    const ONE_LINE: Form = Form { size: vec2(160.0, 24.0), line: 24.0, cost: 0.0 };
    const TWO_LINES: Form = Form { size: vec2(84.0, 44.0), line: 24.0, cost: 0.06 };

    fn place(forms: &[Form], earlier: Option<Stand>) -> NamedPlace<'_>
    {
        return NamedPlace { canvas: CANVAS, middle: CANVAS.center(), size: vec2(200.0, 200.0), forms, most_covered: 0.15, earlier };
    }

    fn marks(marks: Vec<Rect>) -> Obstacles
    {
        return Obstacles { marks, ..Obstacles::default() };
    }

    #[test]
    fn a_long_name_breaks_where_its_lines_are_even_and_keeps_short_words_with_the_next()
    {
        assert_eq!(in_two_lines("Docks & Warehouses"), Some(["Docks &", "Warehouses"]));
        assert_eq!(in_two_lines("East Los Santos"), Some(["East", "Los Santos"]));
        assert_eq!(in_two_lines("Las Venturas"), Some(["Las", "Venturas"]));
        assert_eq!(in_two_lines("The Panopticon"), None, "little is gained");
        assert_eq!(in_two_lines("Harrowgate"), None);
    }

    #[test]
    fn a_name_goes_on_two_lines_where_one_would_be_covered()
    {
        let forms = [ONE_LINE, TWO_LINES];
        let free = place(&forms, None).find(&[], &Obstacles::default()).expect("nothing is in the way");
        assert_eq!((free.stand.form, free.area.center()), (0, CANVAS.center()));
        // Two rows of marks with a gap that only the narrow form fits.
        let column = |x: f32| return Rect::from_center_size(pos2(x, 300.0), vec2(20.0, 400.0));
        let between = marks(vec![column(340.0), column(460.0)]);
        let found = place(&forms, None).find(&[], &between).expect("there is room between them");
        assert_eq!(found.stand.form, 1);
        assert!(covered_share(found.area, &between.marks) <= 0.0);
    }

    #[test]
    fn a_name_keeps_its_place_until_another_is_clearly_better()
    {
        let forms = [ONE_LINE];
        let mark = Rect::from_center_size(CANVAS.center(), vec2(24.0, 24.0));
        let aside = place(&forms, None).find(&[], &marks(vec![mark])).expect("there is room beside it");
        assert!((aside.area.center().y - CANVAS.center().y).abs() > 1.0);
        // On the other side it is as near: it does not hop there.
        let other = NamedPlace { middle: pos2(CANVAS.center().x, CANVAS.center().y + 1.0), ..place(&forms, Some(aside.stand)) };
        assert_eq!(other.find(&[], &marks(vec![mark])).expect("it stays").stand, aside.stand);
        let free = place(&forms, Some(aside.stand)).find(&[], &Obstacles::default()).expect("the middle is free");
        assert!(free.area.center().distance(CANVAS.center()) <= aside.area.center().distance(CANVAS.center()));
    }

    #[test]
    fn a_name_goes_beside_a_line_and_lies_on_it_where_there_is_no_other_place()
    {
        let forms = [ONE_LINE];
        let line = |half: f32| {
            return Obstacles { faint: vec![Rect::from_center_size(CANVAS.center(), vec2(300.0, half * 2.0))], ..Obstacles::default() };
        };
        let beside = place(&forms, None).find(&[], &line(3.0)).expect("there is room");
        assert!(covered_share(beside.area, &line(3.0).faint) <= 0.0);
        assert!(place(&forms, None).find(&[], &line(400.0)).is_some());
    }
}
