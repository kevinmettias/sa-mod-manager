//! Which entry of one list is which of another, when one has more of them.

/// Lists are lined up while so many pairs have to be looked at. In longer ones each is compared with the one at its place.
const MOST_PAIRS: usize = 4_000_000;
/// What a pair is worth when both are the same. Every pair is worth something, so that two that have little in common
/// are still taken for one thing that has changed, when nothing fits better.
const ALIKE: u32 = 1000;

/// An entry of the first list and one of the second, or one that has nothing to be compared with.
pub(super) type Pair = (Option<usize>, Option<usize>);

/// Line two lists up by the bytes that their entries hold, in the order of both.
pub(super) fn lined_up(first: &[Vec<u8>], second: &[Vec<u8>]) -> Vec<Pair>
{
    // Most of a list is as it was. Only what is between the same beginning and the same end is a question.
    let begins = first.iter().zip(second).take_while(|(one, other)| return one == other).count();
    let left = first.len().min(second.len()).saturating_sub(begins);
    let ends = first.iter().rev().zip(second.iter().rev()).take(left).take_while(|(one, other)| return one == other).count();
    let middle = |list: &[Vec<u8>]| return begins..list.len().saturating_sub(ends);
    let (own, other) = (middle(first), middle(second));
    let mut pairs: Vec<Pair> = (0..begins).map(|index| return (Some(index), Some(index))).collect();
    let between = between(first.get(own.clone()).unwrap_or_default(), second.get(other.clone()).unwrap_or_default());
    pairs.extend(between.into_iter().map(|(one, two)| return (one.map(|one| return own.start.saturating_add(one)), two.map(|two| return other.start.saturating_add(two)))));
    pairs.extend((0..ends).map(|index| return (Some(own.end.saturating_add(index)), Some(other.end.saturating_add(index)))));
    return pairs;
}

/// How much two entries have in common, from 1 to a little more than [`ALIKE`].
fn worth(one: &[u8], other: &[u8]) -> u32
{
    let same = one.iter().zip(other).filter(|(one, other)| return one == other).count();
    let longer = one.len().max(other.len()).max(1);
    let share = u32::try_from(same.saturating_mul(1000).checked_div(longer).unwrap_or(0)).unwrap_or(ALIKE);
    return share.min(ALIKE).saturating_add(1);
}

fn between(first: &[Vec<u8>], second: &[Vec<u8>]) -> Vec<Pair>
{
    let (rows, columns) = (first.len(), second.len());
    if rows.saturating_mul(columns) > MOST_PAIRS
    {
        return (0..rows.max(columns)).map(|index| return (Some(index).filter(|index| return *index < rows), Some(index).filter(|index| return *index < columns))).collect();
    }
    // The most that the rest of both lists is worth together, from each place of the first and each of the second on.
    let wide = columns.saturating_add(1);
    let mut best = vec![0_u32; rows.saturating_add(1).saturating_mul(wide)];
    let place = |row: usize, column: usize| return row.saturating_mul(wide).saturating_add(column);
    let at = |best: &[u32], row: usize, column: usize| return best.get(place(row, column)).copied().unwrap_or(0);
    for (row, one) in first.iter().enumerate().rev()
    {
        for (column, other) in second.iter().enumerate().rev()
        {
            let (below, beside) = (row.saturating_add(1), column.saturating_add(1));
            let together = worth(one, other).saturating_add(at(&best, below, beside));
            let most = together.max(at(&best, below, column)).max(at(&best, row, beside));
            if let Some(entry) = best.get_mut(place(row, column))
            {
                *entry = most;
            }
        }
    }
    let mut pairs = Vec::with_capacity(rows.max(columns));
    let (mut row, mut column) = (0, 0);
    while let (Some(one), Some(other)) = (first.get(row), second.get(column))
    {
        let (below, beside) = (row.saturating_add(1), column.saturating_add(1));
        let most = at(&best, row, column);
        if most == worth(one, other).saturating_add(at(&best, below, beside))
        {
            pairs.push((Some(row), Some(column)));
            (row, column) = (below, beside);
        }
        else if most == at(&best, below, column)
        {
            pairs.push((Some(row), None));
            row = below;
        }
        else
        {
            pairs.push((None, Some(column)));
            column = beside;
        }
    }
    pairs.extend((row..rows).map(|row| return (Some(row), None)));
    pairs.extend((column..columns).map(|column| return (None, Some(column))));
    return pairs;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn entries(texts: &[&str]) -> Vec<Vec<u8>>
    {
        return texts.iter().map(|text| return text.as_bytes().to_vec()).collect();
    }

    fn told(first: &[&str], second: &[&str]) -> String
    {
        let name = |list: &[&str], index: Option<usize>| return index.map_or("-".to_string(), |index| return list[index].to_string());
        return lined_up(&entries(first), &entries(second)).into_iter().map(|(one, other)| return format!("{}={}", name(first, one), name(second, other))).collect::<Vec<_>>().join(" ");
    }

    #[test]
    fn what_was_put_in_or_taken_out_is_found_at_any_place()
    {
        assert_eq!(told(&["bus1", "taxi", "bike"], &["bus1", "boat", "taxi", "bike"]), "bus1=bus1 -=boat taxi=taxi bike=bike");
        assert_eq!(told(&["bus1", "taxi", "bike"], &["taxi", "bike"]), "bus1=- taxi=taxi bike=bike");
        assert_eq!(told(&["bus1", "taxi"], &["bus1", "taxi", "bike", "boat"]), "bus1=bus1 taxi=taxi -=bike -=boat");
        assert_eq!(told(&[], &["bus1"]), "-=bus1");
    }

    #[test]
    fn one_that_has_changed_is_still_the_same_one()
    {
        assert_eq!(told(&["bus1", "taxi", "bike"], &["bus2", "boat", "taxo", "bike"]), "bus1=bus2 -=boat taxi=taxo bike=bike");
        assert_eq!(told(&["abcd"], &["wxyz", "vwxy"]), "abcd=wxyz -=vwxy", "with nothing in common the first goes with the first");
    }

    #[test]
    fn all_of_both_lists_are_there_once()
    {
        let first: Vec<Vec<u8>> = (0..300_u32).map(|number| return (number * 7919 % 251).to_le_bytes().to_vec()).collect();
        let mut second = first.clone();
        second.remove(17);
        second.remove(200);
        second.insert(90, vec![1, 2, 3, 4]);
        let pairs = lined_up(&first, &second);
        assert_eq!(pairs.iter().filter_map(|(one, _)| return *one).collect::<Vec<_>>(), (0..300).collect::<Vec<_>>());
        assert_eq!(pairs.iter().filter_map(|(_, other)| return *other).collect::<Vec<_>>(), (0..299).collect::<Vec<_>>());
        assert!(pairs.iter().filter(|(one, other)| return one.zip(*other).is_some_and(|(one, other)| return first[one] == second[other])).count() >= 297);
    }

    #[test]
    fn a_list_that_is_too_long_is_compared_place_by_place()
    {
        let first: Vec<Vec<u8>> = (0..3000_u32).map(|number| return number.to_le_bytes().to_vec()).collect();
        let second: Vec<Vec<u8>> = (0..3001_u32).map(|number| return (number + 100_000).to_le_bytes().to_vec()).collect();
        let pairs = lined_up(&first, &second);
        assert_eq!((pairs.len(), pairs[2999], pairs[3000]), (3001, (Some(2999), Some(2999)), (None, Some(3000))));
    }
}
