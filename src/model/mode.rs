// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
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

/// Whether a safety refusal may be overridden. Unforced unless asked for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum ForceMode
{
    Forced,
    #[default]
    Unforced,
}

impl ForceMode
{
    pub(crate) fn is_forced(self) -> bool
    {
        return matches!(self, ForceMode::Forced);
    }

    pub(crate) fn from_force(value: bool) -> Self
    {
        return if value { ForceMode::Forced } else { ForceMode::Unforced };
    }
}

/// Whether a materialized run also marks its profile active.
#[derive(Clone, Copy)]
pub(crate) enum Activation
{
    Activate,
    LeaveInactive,
}

impl Activation
{
    pub(crate) fn is_active(self) -> bool
    {
        return matches!(self, Activation::Activate);
    }
}

/// Whether an install root maps one file or a whole tree.
#[derive(Clone, Copy)]
pub(crate) enum RootShape
{
    SingleFile,
    Tree,
}

impl RootShape
{
    pub(crate) fn is_single_file(self) -> bool
    {
        return matches!(self, RootShape::SingleFile);
    }
}
