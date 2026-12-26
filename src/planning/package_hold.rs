//! One package set, and one set of save-name answers, for the whole of an
//! operation that changes files.

use super::save_names::{HeldSaveNames, SaveNameAnswers};
use crate::capabilities::package_store::{HeldPackages, PackageSet, platform_packages};

/// What an operation holds until it drops: see [`hold_packages`].
pub(crate) struct OperationHold
{
    _packages: Option<HeldPackages>,
    _save_names: HeldSaveNames,
}

/// Answer every package lookup of the calling operation from the packages as
/// they are now, until the returned value drops.
///
/// A run, an install, a rollback or an environment build resolves its game
/// many times and asks package rules once per file. Editing a package
/// meanwhile must not give its later steps other rules than its first ones.
/// Operations nest: an inner one keeps the set the outer one holds. Packages
/// that cannot be read are not held; every lookup then reports that itself.
pub(crate) fn hold_packages() -> OperationHold
{
    return HeldOperation::of_this_thread().hold();
}

/// What the operation on the calling thread holds, for the threads it starts:
/// a hold answers only the thread that took it.
pub(crate) struct HeldOperation
{
    packages: Option<PackageSet>,
    save_names: SaveNameAnswers,
}

impl HeldOperation
{
    pub(crate) fn of_this_thread() -> Self
    {
        return Self {
            packages: platform_packages(),
            save_names: SaveNameAnswers::of_this_thread(),
        };
    }

    pub(crate) fn hold(&self) -> OperationHold
    {
        return OperationHold {
            _packages: self.packages.as_ref().map(PackageSet::hold_for_run),
            _save_names: self.save_names.hold(),
        };
    }
}
