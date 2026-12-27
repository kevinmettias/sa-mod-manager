//! Reading a plugin's plan for a rewritten archive, and writing the file it
//! describes.

use super::ArchiveEdit;
use crate::adapter_codecs::CodecSet;
use crate::prelude::*;
use std::io::{Read, Seek, SeekFrom, Write};

/// Room a plan may use beyond its sources, for alignment. A plan that needs
/// more is broken, and could otherwise fill the disk with zeroes.
const PADDING_ALLOWANCE: u64 = 1024 * 1024;
/// The part of that room each new entry adds: no format aligns to more.
const PADDING_PER_EDIT: u64 = 64 * 1024;

const COPY_BUFFER_BYTES: usize = 1024 * 1024;

/// A run of the new archive's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Segment
{
    /// Bytes of the archive as it is.
    Source { offset: u64, length: u64 },
    /// Bytes of the new file of one edit, named by its place in the request.
    Payload { edit: usize, offset: u64, length: u64 },
    Zero { length: u64 },
}

impl Segment
{
    const fn length(self) -> u64
    {
        return match self
        {
            Self::Source { length, .. } | Self::Payload { length, .. } | Self::Zero { length } => length,
        };
    }
}

/// A new archive: the prefix, then each segment in order.
#[derive(Debug)]
pub(super) struct WritePlan
{
    prefix: Vec<u8>,
    segments: Vec<Segment>,
    /// What became of each edit, in the order they were asked for.
    pub(super) entries: Vec<PlannedEntry>,
}

#[derive(Debug, serde::Deserialize)]
pub(in crate::workspace) struct PlannedEntry
{
    /// The entry the plugin replaced, in the archive's spelling.
    pub(in crate::workspace) entry: String,
    /// Whether the archive already had that entry.
    pub(in crate::workspace) replaced: bool,
}

#[derive(serde::Deserialize)]
struct PlanAnswer
{
    prefix_hex: String,
    segments: Vec<Segment>,
    /// Not given for an archive without an entry.
    #[serde(default)]
    edits: Vec<PlannedEntry>,
}

impl WritePlan
{
    pub(super) fn parse(answer: &serde_json::Value) -> Result<Self, String>
    {
        let answer = <PlanAnswer as serde::Deserialize>::deserialize(answer)
            .map_err(|err| return err.to_string())?;
        return Ok(Self {
            prefix: CodecSet::decode_plugin_hex(&answer.prefix_hex)?,
            segments: answer.segments,
            entries: answer.edits,
        });
    }

    /// Refuse a plan that reads past its sources or writes far more than they
    /// hold, before anything is written.
    fn check_bounds(&self, source: u64, payloads: &[u64]) -> Result<(), String>
    {
        let prefix = self.prefix.len() as u64;
        let limit = payloads.iter().fold(
            prefix.saturating_add(source).saturating_add(PADDING_ALLOWANCE),
            |room, payload| return room.saturating_add(*payload).saturating_add(PADDING_PER_EDIT),
        );
        let mut total = prefix;
        for segment in &self.segments
        {
            let (offset, available, what) = match *segment
            {
                Segment::Source { offset, .. } => (offset, source, "archive"),
                Segment::Payload { edit, offset, .. } =>
                {
                    let payload = payloads
                        .get(edit)
                        .ok_or_else(|| return format!("it names an edit nobody asked for ({segment:?})"))?;
                    (offset, *payload, "new entry")
                }
                Segment::Zero { .. } => (0, u64::MAX, "padding"),
            };
            let is_inside = offset.checked_add(segment.length()).is_some_and(|end| return end <= available);
            if !is_inside
            {
                return Err(format!("it reads past the end of the {what} ({segment:?})"));
            }
            total = total.saturating_add(segment.length());
        }
        if total > limit
        {
            return Err(format!("it writes {total} bytes where at most {limit} can be right"));
        }
        return Ok(());
    }
}

/// Write the planned archive to `staged`, which must not exist yet, and flush
/// it to the disk.
pub(super) fn write(
    plan: &WritePlan,
    archive: &Path,
    edits: &[ArchiveEdit<'_>],
    staged: &Path,
) -> Result<(), AppError>
{
    let mut source = SizedFile::open(archive)?;
    let payloads: Vec<u64> = edits
        .iter()
        .map(|edit| return Ok(SizedFile::open(edit.payload)?.length))
        .collect::<Result<_, AppError>>()?;
    plan.check_bounds(source.length, &payloads).map_err(|reason| {
        return AppError::Usage(format!("the plan for {} is invalid: {reason}", archive.display()));
    })?;
    let describe = || return format!("write {}", staged.display());
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staged)
        .with_context(describe)?;
    output.write_all(&plan.prefix).with_context(describe)?;
    for segment in &plan.segments
    {
        match *segment
        {
            Segment::Source { offset, length } => source.copy_to(&mut output, offset, length),
            // One at a time: a car pack is more files than a process may hold open.
            Segment::Payload { edit, offset, length } => match edits.get(edit)
            {
                Some(edit) => SizedFile::open(edit.payload)?.copy_to(&mut output, offset, length),
                None => Err(std::io::Error::from(std::io::ErrorKind::InvalidInput)),
            },
            Segment::Zero { length } => copy_exactly(&mut std::io::repeat(0), &mut output, length),
        }
        .with_context(describe)?;
    }
    return output.sync_all().with_context(describe);
}

/// An open file and its size when it was opened.
struct SizedFile
{
    file: fs::File,
    length: u64,
}

impl SizedFile
{
    fn open(path: &Path) -> Result<Self, AppError>
    {
        let describe = || return format!("read {}", path.display());
        let file = fs::File::open(path).with_context(describe)?;
        let length = file.metadata().with_context(describe)?.len();
        return Ok(Self { file, length });
    }

    fn copy_to(&mut self, output: &mut fs::File, offset: u64, length: u64) -> std::io::Result<()>
    {
        self.file.seek(SeekFrom::Start(offset))?;
        return copy_exactly(&mut self.file, output, length);
    }
}

/// Copy `length` bytes, failing when the input ends before.
fn copy_exactly(input: &mut dyn Read, output: &mut fs::File, length: u64) -> std::io::Result<()>
{
    let mut reader = std::io::BufReader::with_capacity(COPY_BUFFER_BYTES, input.take(length));
    let copied = std::io::copy(&mut reader, output)?;
    if copied != length
    {
        return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
    }
    return Ok(());
}
