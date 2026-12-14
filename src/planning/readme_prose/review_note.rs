//! Whether a readme instruction was auto-proposed, and the confidence reason shown when it needs review.

/// Whether a readme instruction was auto-proposed or needs review.
#[derive(Clone, Copy)]
pub(crate) enum ReviewNote
{
    AutoProposed,
    NeedsReview,
}

impl ReviewNote
{
    pub(super) fn is_auto(self) -> bool
    {
        return matches!(self, ReviewNote::AutoProposed);
    }
}

/// The most specific confidence reason as a parenthetical, for review/warning
/// notes: score reasons are pushed from generic to explanatory, so the last
/// one names the actual problem. An auto-proposed instruction needs none.
pub(crate) fn review_reason_note(reasons: &[String], note: ReviewNote) -> String
{
    if note.is_auto()
    {
        return String::new();
    }
    return match reasons.last()
    {
        Some(reason) => format!(" ({reason})"),
        None => String::new(),
    };
}
