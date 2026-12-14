//! Whether a destructive command was confirmed with `--yes`.


/// Whether a destructive command was explicitly confirmed with `--yes`.
#[derive(Clone, Copy)]
pub(super) enum Confirmation
{
    Confirmed,
    Unconfirmed,
}

impl Confirmation
{
    pub(super) fn from_yes(value: bool) -> Self
    {
        return if value { Confirmation::Confirmed } else { Confirmation::Unconfirmed };
    }

    pub(super) fn is_confirmed(self) -> bool
    {
        return matches!(self, Confirmation::Confirmed);
    }
}
