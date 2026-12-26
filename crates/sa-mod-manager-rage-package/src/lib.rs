//! RAGE package files (`.rpf`): what one holds, and how to replace an entry.
//!
//! GTA V's version 7 can be written when its table of contents is readable:
//! the packages mod tools make. The retail packages have an encrypted table and
//! are refused. GTA IV's versions 2 and 3 are listed and never written.

mod version_2;
mod version_7;

use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{
    ArchiveListing, EditPlan, EntryEdit, RangeReader, ReplacePlan, Replacement, read_u32,
};

/// The package versions, told apart by the first four bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageVersion
{
    Two,
    Three,
    Seven,
}

impl PackageVersion
{
    fn from_head(head: &[u8]) -> Result<Self, String>
    {
        return match read_u32(head, 0)?
        {
            0x3246_5052 => Ok(Self::Two),
            0x3346_5052 => Ok(Self::Three),
            0x5250_4637 => Ok(Self::Seven),
            other => Err(format!("the file is not a known RPF package (it starts with {other:#010x})")),
        };
    }
}

/// Whether an archive starts as one of the package versions read here.
pub fn is_rage_package(head: &[u8]) -> bool
{
    return PackageVersion::from_head(head).is_ok();
}

/// Every file of a package under its full path, with the bytes stored for it.
///
/// # Errors
/// When the table of contents is encrypted or damaged.
pub fn list_rage_package<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<ArchiveListing, String>
{
    return match PackageVersion::from_head(&reader.read(0, 4)?)?
    {
        PackageVersion::Two => version_2::list(reader, version_2::Names::Text),
        PackageVersion::Three => version_2::list(reader, version_2::Names::Hashed),
        PackageVersion::Seven => version_7::list(reader),
    };
}

/// How to write a package with files replaced, all in one rewrite.
///
/// # Errors
/// When the version is never written, the package is refused, or an edit names
/// no file of it or a file another edit already replaces.
pub fn plan_rage_package_edits<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    edits: &[EntryEdit<'_>],
) -> Result<EditPlan, String>
{
    return match PackageVersion::from_head(&reader.read(0, 4)?)?
    {
        PackageVersion::Two | PackageVersion::Three => version_2::refuse_replacement(reader),
        PackageVersion::Seven => version_7::plan_edits(reader, edits),
    };
}

/// How to write a package with one file replaced.
///
/// # Errors
/// When the version is never written, or the package is refused.
pub fn plan_rage_package_replacement<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    replacement: &Replacement<'_>,
) -> Result<ReplacePlan, String>
{
    let Replacement { entry, length, head } = *replacement;
    return plan_rage_package_edits(reader, &[EntryEdit { entry, length, head }])?.into_single();
}
