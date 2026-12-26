//! What an archive holds, and how to write a copy of it with one entry
//! replaced, without naming any archive format.
//!
//! A format crate reads an archive through [`RangeReader`], answers what it
//! holds as an [`ArchiveListing`], and answers a replacement as a
//! [`ReplacePlan`]: bytes the format computed, then ranges copied from the
//! archive or the replacement file. Whoever writes the file needs no knowledge
//! of the format, and a format crate never writes a file.

mod listing;
mod range_reader;
mod replace_plan;

pub use self::listing::{ArchiveEntry, ArchiveListing};
pub use self::range_reader::{RangeReader, read_u32};
pub use self::replace_plan::{EditPlan, EditSegment, EditedEntry, EntryEdit, check_edits};
pub use self::replace_plan::{PlanSegment, ReplacePlan, Replacement};
