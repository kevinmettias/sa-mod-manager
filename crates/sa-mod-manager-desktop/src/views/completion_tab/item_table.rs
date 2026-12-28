//! Where the facts of the rows of a list stand: the numbers behind the names at a common right
//! edge, so that prices can be compared down the list, and the words behind them.
//!
//! Nothing is drawn here. A row tells how wide its parts are, and gets the edges for them.

/// When, category, giver, characters and district: the most important first.
pub(super) const WORDS: usize = 5;

/// How far it is, what it adds and what it costs.
pub(super) const NUMBERS: usize = 3;

/// Between two columns.
pub(super) const COLUMN_GAP: f32 = 14.0;

/// So much more may be between them where the list has the room.
const MOST_EXTRA_GAP: f32 = 18.0;

/// No column of words is wider for the sake of a few long ones.
const MOST_WORDS: f32 = 190.0;

/// The names have so much of a row before the words behind them have to move.
const NAMES_SHARE: f32 = 0.6;

/// Names that are longer than most by more than this do not decide where the numbers and
/// the words of all the others stand.
const FAR_LONGER: f32 = 60.0;

/// How much room the parts of a row take, and zero for what it does not tell.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RowWidths
{
    /// Where the name ends, from the left edge of the row.
    pub(super) name: f32,
    pub(super) words: [f32; WORDS],
    pub(super) numbers: [f32; NUMBERS],
}

/// The edges of the columns, from the left edge of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ItemTable
{
    /// Where each kind of words begins, unless the one before it needs more room.
    pub(super) words: [f32; WORDS],
    /// Where each number ends.
    pub(super) numbers: [f32; NUMBERS],
}

/// So wide that so many of ten fit.
fn room_for(widths: impl Iterator<Item = f32>, of_ten: usize) -> f32
{
    let mut all: Vec<f32> = widths.collect();
    all.sort_by(f32::total_cmp);
    let last = all.len().saturating_mul(of_ten).div_ceil(10).saturating_sub(1);
    return all.get(last).copied().unwrap_or(0.0);
}

/// What these columns take together, each with the gap before it.
pub(super) fn with_gaps(widths: &[f32]) -> f32
{
    return widths.iter().filter(|width| return **width > 0.0).map(|width| return width + COLUMN_GAP).sum();
}

/// The widest of each column.
fn widest<const COLUMNS: usize>(rows: &[RowWidths], of: impl Fn(&RowWidths) -> [f32; COLUMNS]) -> [f32; COLUMNS]
{
    let mut all = [0.0_f32; COLUMNS];
    for row in rows
    {
        for (widest, width) in all.iter_mut().zip(of(row))
        {
            *widest = widest.max(width);
        }
    }
    return all;
}

/// The width with which most rows tell all they have to tell. A few long names or districts
/// do not count, for they would cost the list its second column.
pub(super) fn enough_width(rows: &[RowWidths]) -> f32
{
    return width_for(rows, 7);
}

/// The width with which all but a few rows, whose words are cut off, tell all they have to
/// tell: a list does well with that where something else is glad of the room.
pub(super) fn ample_width(rows: &[RowWidths]) -> f32
{
    return width_for(rows, 8);
}

/// The width with which so many of ten rows tell everything, and the names are whole.
fn width_for(rows: &[RowWidths], of_ten: usize) -> f32
{
    let numbers = with_gaps(&widest(rows, |row| return row.numbers));
    let whole = room_for(rows.iter().map(|row| return row.name + with_gaps(&row.words)), of_ten);
    let names = room_for(rows.iter().map(|row| return row.name), 9);
    return numbers + whole.max(names);
}

/// The width with which every row tells all it has to tell.
pub(super) fn whole_width(rows: &[RowWidths]) -> f32
{
    let name = rows.iter().map(|row| return row.name).fold(0.0, f32::max);
    let words = widest(rows, |row| return row.words).map(|width| return width.min(MOST_WORDS));
    return name + with_gaps(&words) + with_gaps(&widest(rows, |row| return row.numbers));
}

impl ItemTable
{
    /// The columns for rows of this width: the numbers close to the names, then the words.
    ///
    /// Each kind of words has a column where all of them have the room. Otherwise they follow
    /// each other, and only the first ones stand below each other.
    pub(super) fn of(rows: &[RowWidths], width: f32) -> Self
    {
        let numbers = widest(rows, |row| return row.numbers);
        let words = widest(rows, |row| return row.words).map(|width| return width.min(MOST_WORDS));
        let taken = with_gaps(&words) + with_gaps(&numbers);
        let names = |of_ten: usize| return room_for(rows.iter().map(|row| return row.name), of_ten);
        let most = names(9);
        let longest = Some(names(10)).filter(|longest| return longest - most <= FAR_LONGER).unwrap_or(most);
        if let Some(name) = [longest, most].into_iter().find(|name| return name + taken <= width)
        {
            let columns: f32 = words.iter().chain(&numbers).filter(|width| return **width > 0.0).map(|_| return 1.0).sum();
            let gap = COLUMN_GAP + ((width - name - taken) / columns.max(1.0)).min(MOST_EXTRA_GAP);
            let (numbers, mut edge) = Self::numbers_behind(name, &numbers, gap);
            let words = words.map(|width| {
                let begins = edge + gap;
                edge = if width > 0.0 { begins + width } else { edge };
                return begins;
            });
            return Self { words, numbers };
        }
        // Where not even that has the room, a few longer names reach over the edge, and what
        // is behind them moves.
        let left = width - with_gaps(&numbers) - room_for(rows.iter().map(|row| return with_gaps(&row.words)), 7);
        let name = [longest, most].into_iter().find(|name| return *name <= left).unwrap_or_else(|| return names(8).min(left.max(width * NAMES_SHARE)));
        let (numbers, edge) = Self::numbers_behind(name, &numbers, COLUMN_GAP);
        return Self { words: [edge + COLUMN_GAP; WORDS], numbers };
    }

    /// Where each of the numbers behind this edge ends, and all of them.
    fn numbers_behind(mut edge: f32, widths: &[f32; NUMBERS], gap: f32) -> ([f32; NUMBERS], f32)
    {
        let ends = widths.map(|width| {
            edge += if width > 0.0 { gap + width } else { 0.0 };
            return edge;
        });
        return (ends, edge);
    }
}

/// What several names of a list begin with, up to a colon: `Border patrol` of
/// `Border patrol: Raton Canyon`. It is read once, and then what comes behind it.
pub(super) fn shared_beginnings<'n>(names: impl Iterator<Item = &'n str>) -> std::collections::HashSet<&'n str>
{
    let mut seen = std::collections::HashSet::new();
    let beginnings = names.filter_map(|name| return name.split_once(": ")).map(|(beginning, _)| return beginning);
    return beginnings.filter(|beginning| return !seen.insert(*beginning)).collect();
}

/// The name of a place at the end of a name, apart from it: `Ship It` and `Black Bottom` of
/// `Ship It (Black Bottom)`.
pub(super) fn without_its_place<'n>(name: &'n str, area: Option<&str>) -> Option<(&'n str, &'n str)>
{
    let (rest, place) = name.strip_suffix(')')?.rsplit_once(" (")?;
    return (Some(place) == area && !rest.is_empty()).then_some((rest, place));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A row with a name of this width, a district and a price.
    fn row(name: f32, district: f32, price: f32) -> RowWidths
    {
        return RowWidths { name, words: [0.0, 0.0, 0.0, 0.0, district], numbers: [0.0, 0.0, price] };
    }

    #[test]
    fn prices_end_at_one_edge_and_districts_begin_at_one()
    {
        let rows = [row(100.0, 80.0, 40.0), row(160.0, 60.0, 50.0), row(120.0, 0.0, 30.0)];
        let table = ItemTable::of(&rows, 500.0);
        let gap = COLUMN_GAP + MOST_EXTRA_GAP;
        assert_eq!(table.numbers.last(), Some(&(160.0 + gap + 50.0)), "right behind the longest name");
        assert_eq!(table.words, [160.0 + gap + 50.0 + gap; WORDS]);
    }

    #[test]
    fn the_gaps_shrink_before_a_column_goes()
    {
        let rows = [row(160.0, 80.0, 50.0)];
        let table = ItemTable::of(&rows, 160.0 + 80.0 + 50.0 + 2.0 * COLUMN_GAP + 6.0);
        assert_eq!(table.numbers.last(), Some(&(160.0 + 50.0 + COLUMN_GAP + 3.0)));
        assert_eq!(table.words.last(), Some(&(160.0 + 50.0 + 2.0 * COLUMN_GAP + 6.0)), "and the district up to the right edge");
    }

    #[test]
    fn two_kinds_of_words_have_a_column_each_or_follow_each_other()
    {
        let giver = |name: f32| return RowWidths { name, words: [0.0, 0.0, 70.0, 0.0, 90.0], numbers: [0.0; NUMBERS] };
        let rows = [giver(100.0), giver(140.0)];
        let wide = ItemTable::of(&rows, 600.0);
        let [_, _, person, _, district] = wide.words;
        assert!(district >= person + 70.0 + COLUMN_GAP, "{wide:?}");
        let narrow = ItemTable::of(&rows, 300.0);
        let [_, _, person, _, district] = narrow.words;
        assert!((person - district).abs() < 0.01, "they begin at one edge, and the second goes behind the first");
        assert!(person >= 150.0, "the names keep more than half of the row: {narrow:?}");
    }

    #[test]
    fn words_that_few_rows_have_do_not_push_the_numbers_out_of_line()
    {
        let mut rows = vec![row(150.0, 0.0, 50.0); 9];
        rows.push(row(190.0, 90.0, 60.0));
        let table = ItemTable::of(&rows, 320.0);
        assert_eq!(table.numbers.last(), Some(&(190.0 + COLUMN_GAP + 60.0)), "behind the longest name, for there is room");
    }

    #[test]
    fn one_long_name_does_not_cost_the_second_column()
    {
        let mut rows = vec![row(120.0, 60.0, 0.0); 19];
        let usual = enough_width(&rows);
        rows.push(row(400.0, 60.0, 0.0));
        assert!((enough_width(&rows) - usual).abs() < 0.01);
        let table = ItemTable::of(&rows, 260.0);
        assert!(table.words.iter().all(|begins| return *begins < 170.0), "nor does it move the words of the others: {table:?}");
        let wide = ItemTable::of(&rows, 900.0);
        assert_eq!(wide.words.last(), Some(&(120.0 + COLUMN_GAP + MOST_EXTRA_GAP)), "not even where there is room");
        assert!((enough_width(&[]) - 0.0).abs() < 0.01, "an empty list needs nothing");
    }

    #[test]
    fn what_names_have_in_common_is_known()
    {
        let names = ["Border patrol: Raton Canyon", "Border patrol: Tataviam", "Arrest: Grapeseed", "Burial"];
        assert_eq!(shared_beginnings(names.into_iter()), std::collections::HashSet::from(["Border patrol"]));
    }

    #[test]
    fn only_the_district_is_taken_off_a_name()
    {
        assert_eq!(without_its_place("Ship It (Black Bottom)", Some("Black Bottom")), Some(("Ship It", "Black Bottom")));
        assert_eq!(without_its_place("Mulholland Intersection (jump 57)", Some("Mulholland")), None);
        assert_eq!(without_its_place("Ship It", Some("Ship It")), None);
        assert_eq!(without_its_place(" (Docks)", Some("Docks")), None, "nothing of the name would be left");
    }
}
