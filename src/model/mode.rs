/// Whether an operation may change state or only reports what it would do.
#[derive(Clone, Copy)]
pub(crate) enum DryRun
{
    Check,
    Apply,
}

impl DryRun
{
    pub(crate) fn is_check(self) -> bool
    {
        return matches!(self, DryRun::Check);
    }

    pub(crate) fn from_dry_run(value: bool) -> Self
    {
        return if value { DryRun::Check } else { DryRun::Apply };
    }
}

/// How thoroughly a library or environment comparison hashes content.
#[derive(Clone, Copy)]
pub(crate) enum HashDepth
{
    Full,
    Quick,
}

impl HashDepth
{
    pub(crate) fn is_full(self) -> bool
    {
        return matches!(self, HashDepth::Full);
    }
}
