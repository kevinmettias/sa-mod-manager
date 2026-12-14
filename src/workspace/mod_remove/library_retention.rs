//! Whether removing a mod keeps its extracted library source in place.

/// Whether removal leaves the mod's extracted library source in place.
#[derive(Clone, Copy)]
pub(crate) enum LibraryRetention
{
    Keep,
    Discard,
}

impl LibraryRetention
{
    pub(super) fn is_keeping(self) -> bool
    {
        return matches!(self, LibraryRetention::Keep);
    }
}
