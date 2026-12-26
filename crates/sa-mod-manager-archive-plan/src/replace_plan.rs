//! The write plan of an archive with some of its entries replaced.

use std::collections::BTreeSet;

/// The file that takes an entry's place. A format sees its size and first
/// bytes; the writer copies the rest.
#[derive(Clone, Copy, Debug)]
pub struct Replacement<'a>
{
    pub entry: &'a str,
    pub length: u64,
    /// The file's first bytes, for a format that records what kind of data an
    /// entry holds.
    pub head: &'a [u8],
}

/// One range of the new archive, after its prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanSegment
{
    /// Copied from the archive the entry is replaced in.
    Source { offset: u64, length: u64 },
    /// Copied from the replacement file.
    Payload { offset: u64, length: u64 },
    Zero { length: u64 },
}

/// The new archive: `prefix`, then each segment in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplacePlan
{
    pub prefix: Vec<u8>,
    pub segments: Vec<PlanSegment>,
    /// The entry's name as the archive spells it.
    pub entry: String,
    /// Whether the entry existed, rather than being added.
    pub replaced: bool,
}

impl ReplacePlan
{
    /// Add a range, leaving out an empty one.
    pub fn push(&mut self, segment: PlanSegment)
    {
        let length = match segment
        {
            PlanSegment::Source { length, .. }
            | PlanSegment::Payload { length, .. }
            | PlanSegment::Zero { length } => length,
        };
        if length > 0
        {
            self.segments.push(segment);
        }
    }

    /// The archive this plan describes, built in memory. It is what a plan
    /// means, and what the format crates check their plans with.
    ///
    /// # Errors
    /// When a segment names bytes its input does not have.
    pub fn apply(&self, source: &[u8], payload: &[u8]) -> Result<Vec<u8>, String>
    {
        let mut output = self.prefix.clone();
        for segment in &self.segments
        {
            match *segment
            {
                PlanSegment::Source { offset, length } => output.extend(range(source, offset, length)?),
                PlanSegment::Payload { offset, length } => output.extend(range(payload, offset, length)?),
                PlanSegment::Zero { length } =>
                {
                    let end = usize::try_from(length)
                        .ok()
                        .and_then(|length| return output.len().checked_add(length))
                        .ok_or_else(|| return "a zero segment is too long".to_string())?;
                    output.resize(end, 0);
                }
            }
        }
        return Ok(output);
    }
}

/// A file that takes an entry's place, or becomes a new one. A format sees its
/// size and first bytes; the writer copies the rest.
#[derive(Clone, Copy, Debug)]
pub struct EntryEdit<'a>
{
    pub entry: &'a str,
    pub length: u64,
    /// The file's first bytes, for a format that records what kind of data an
    /// entry holds.
    pub head: &'a [u8],
}

/// Refuse a request that edits nothing, or edits one entry twice: which file an
/// entry ends up holding is settled before a plan is asked for.
///
/// # Errors
/// When there is no edit, or two name the same entry. Names are compared as
/// the games do: without case.
pub fn check_edits(edits: &[EntryEdit<'_>]) -> Result<(), String>
{
    if edits.is_empty()
    {
        return Err("no entry to replace was named".to_string());
    }
    let mut names = BTreeSet::new();
    let repeated = edits.iter().find(|edit| return !names.insert(edit.entry.to_ascii_lowercase()));
    return match repeated
    {
        Some(edit) => Err(format!("`{}` is replaced twice in one request", edit.entry)),
        None => Ok(()),
    };
}

/// One range of the new archive, after its prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditSegment
{
    /// Copied from the archive as it is.
    Source { offset: u64, length: u64 },
    /// Copied from the file of one edit, named by its place in the request.
    Payload { edit: usize, offset: u64, length: u64 },
    Zero { length: u64 },
}

/// What one edit did to the archive's entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditedEntry
{
    /// The entry's name as the archive spells it.
    pub name: String,
    /// Whether the entry existed, rather than being added.
    pub replaced: bool,
}

/// The new archive: `prefix`, then each segment in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPlan
{
    pub prefix: Vec<u8>,
    pub segments: Vec<EditSegment>,
    /// One for each edit, in the request's order.
    pub entries: Vec<EditedEntry>,
}

impl EditPlan
{
    /// Add a range. An empty one is left out, and a range of the archive that
    /// continues the one before joins it.
    pub fn push(&mut self, segment: EditSegment)
    {
        let length = match segment
        {
            EditSegment::Source { length, .. }
            | EditSegment::Payload { length, .. }
            | EditSegment::Zero { length } => length,
        };
        if length == 0
        {
            return;
        }
        if let EditSegment::Source { offset, .. } = segment
            && let Some(EditSegment::Source { offset: start, length: held }) = self.segments.last_mut()
            && start.checked_add(*held) == Some(offset)
            && let Some(joined) = held.checked_add(length)
        {
            *held = joined;
            return;
        }
        self.segments.push(segment);
    }

    /// The archive this plan describes, built in memory from the archive and
    /// each edit's file. It is what a plan means, and what the format crates
    /// check their plans with.
    ///
    /// # Errors
    /// When a segment names bytes its input does not have.
    pub fn apply(&self, source: &[u8], payloads: &[&[u8]]) -> Result<Vec<u8>, String>
    {
        let mut output = self.prefix.clone();
        for segment in &self.segments
        {
            match *segment
            {
                EditSegment::Source { offset, length } => output.extend(range(source, offset, length)?),
                EditSegment::Payload { edit, offset, length } =>
                {
                    let payload = payloads
                        .get(edit)
                        .ok_or_else(|| return format!("a plan names edit {edit}, which was not asked for"))?;
                    output.extend(range(payload, offset, length)?);
                }
                EditSegment::Zero { length } =>
                {
                    let end = usize::try_from(length)
                        .ok()
                        .and_then(|length| return output.len().checked_add(length))
                        .ok_or_else(|| return "a zero segment is too long".to_string())?;
                    output.resize(end, 0);
                }
            }
        }
        return Ok(output);
    }

    /// A plan of one edit in the one-entry protocol.
    ///
    /// # Errors
    /// When the plan is not of exactly one edit.
    pub fn into_single(self) -> Result<ReplacePlan, String>
    {
        let mut entries = self.entries.into_iter();
        let (Some(edited), None) = (entries.next(), entries.next()) else
        {
            return Err("the plan is not of one entry".to_string());
        };
        let segments = self
            .segments
            .into_iter()
            .map(|segment| {
                return match segment
                {
                    EditSegment::Source { offset, length } => PlanSegment::Source { offset, length },
                    EditSegment::Payload { offset, length, .. } => PlanSegment::Payload { offset, length },
                    EditSegment::Zero { length } => PlanSegment::Zero { length },
                };
            })
            .collect();
        return Ok(ReplacePlan {
            prefix: self.prefix,
            segments,
            entry: edited.name,
            replaced: edited.replaced,
        });
    }
}

fn range(bytes: &[u8], offset: u64, length: u64) -> Result<&[u8], String>
{
    let start = usize::try_from(offset).ok();
    let end = offset
        .checked_add(length)
        .and_then(|end| return usize::try_from(end).ok());
    return start
        .zip(end)
        .and_then(|(start, end)| return bytes.get(start..end))
        .ok_or_else(|| return format!("a plan copies {length} bytes at {offset}, past the end"));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_plan_is_its_prefix_then_its_segments()
    {
        let mut plan = ReplacePlan {
            prefix: b"head".to_vec(),
            segments: Vec::new(),
            entry: "a".to_string(),
            replaced: true,
        };
        plan.push(PlanSegment::Source { offset: 2, length: 2 });
        plan.push(PlanSegment::Zero { length: 0 });
        plan.push(PlanSegment::Payload { offset: 0, length: 3 });
        plan.push(PlanSegment::Zero { length: 2 });
        assert_eq!(plan.segments.len(), 3, "an empty segment is left out");
        assert_eq!(plan.apply(b"abcd", b"new"), Ok(b"headcdnew\0\0".to_vec()));
        plan.push(PlanSegment::Source { offset: 3, length: 2 });
        assert!(plan.apply(b"abcd", b"new").is_err());
    }

    #[test]
    fn a_plan_takes_each_payload_from_its_own_edit()
    {
        let mut plan = EditPlan { prefix: b"head".to_vec(), segments: Vec::new(), entries: Vec::new() };
        plan.push(EditSegment::Payload { edit: 1, offset: 0, length: 2 });
        plan.push(EditSegment::Source { offset: 0, length: 0 });
        plan.push(EditSegment::Source { offset: 1, length: 1 });
        plan.push(EditSegment::Source { offset: 2, length: 2 });
        plan.push(EditSegment::Zero { length: 1 });
        plan.push(EditSegment::Payload { edit: 0, offset: 1, length: 2 });
        assert_eq!(plan.segments.len(), 4, "neighbouring ranges of the archive are one");
        assert_eq!(plan.apply(b"abcd", &[b"one", b"two"]), Ok(b"headtwbcd\0ne".to_vec()));
        plan.push(EditSegment::Source { offset: 3, length: 2 });
        assert!(plan.apply(b"abcd", &[b"one", b"two"]).is_err(), "a range past the archive's end");
        plan.segments.pop();
        plan.push(EditSegment::Payload { edit: 2, offset: 0, length: 1 });
        assert!(plan.apply(b"abcd", &[b"one", b"two"]).is_err(), "an edit nobody asked for");
    }

    #[test]
    fn a_request_names_each_entry_once()
    {
        let edit = |entry| return EntryEdit { entry, length: 1, head: b"" };
        assert!(check_edits(&[]).is_err());
        assert_eq!(check_edits(&[edit("a.dff"), edit("b.dff")]), Ok(()));
        let repeated = check_edits(&[edit("a.dff"), edit("A.DFF")]).expect_err("one entry twice");
        assert!(repeated.contains("`A.DFF`"), "{repeated}");
    }
}
