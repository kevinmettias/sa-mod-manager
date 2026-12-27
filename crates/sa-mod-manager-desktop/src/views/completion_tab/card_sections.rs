//! The cards of many districts or people put together by what is left there:
//! first where something can be done now, then what waits, then what is complete.

use super::listing::ItemGroup;
use super::sections::{SectionHead, When};

/// So many rows of cards are taken in at a glance, and need no headings.
const ROWS_WITHOUT_HEADINGS: usize = 3;

/// Cards that stand together, and what stands over them.
pub(super) struct CardSection<'a>
{
    /// None where the cards are few or all of one kind.
    pub(super) head: Option<SectionHead>,
    pub(super) groups: Vec<&'a ItemGroup>,
}

fn when_of(group: &ItemGroup) -> When
{
    if group.done >= group.total
    {
        return When::Done;
    }
    return match (group.open.now, group.open.now_in_words())
    {
        (0, Some(_)) => When::Later,
        (0, None) => When::Unsaid,
        _ => When::Now,
    };
}

fn head_of(when: When) -> SectionHead
{
    let text = match when
    {
        When::Now => "Something to do now",
        When::Later => "Nothing to do yet",
        When::Unsaid | When::Missed => "Something left",
        When::Done => "Complete",
    };
    return SectionHead { when, text: text.to_string() };
}

/// The cards in their sections, each in the order it had. `is_ordered` tells
/// that the order itself says something, as that of the story does.
pub(super) fn card_sections<'a>(groups: Vec<&'a ItemGroup>, columns: usize, is_ordered: bool) -> Vec<CardSection<'a>>
{
    let mut found: Vec<When> = groups.iter().map(|group| return when_of(group)).collect();
    found.sort_unstable();
    found.dedup();
    if is_ordered || found.len() < 2 || groups.len() <= columns.saturating_mul(ROWS_WITHOUT_HEADINGS)
    {
        return vec![CardSection { head: None, groups }];
    }
    let section = |when: When| {
        let together = groups.iter().copied().filter(|group| return when_of(group) == when).collect();
        return CardSection { head: Some(head_of(when)), groups: together };
    };
    return found.into_iter().map(section).collect();
}
