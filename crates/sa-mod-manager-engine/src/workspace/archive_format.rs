//! Reading an archive and writing changed copies of it, through the plugin that
//! reads its format.
//!
//! No archive format is known here. A package plugin with the `archive_format`
//! operation claims the file extensions it handles, and the plugin that claims
//! the archive's extension answers what the archive holds (`verify`) and how
//! to write it with entries replaced (`plan_replace`) or without one
//! (`plan_remove`). All edits of an archive
//! are one plan and one write, however many files they are. The host writes the
//! planned file beside the archive, has the plugin verify that file, and then
//! compares it with the original itself. A wrong plan is refused before
//! anything replaces the archive.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::PluginOperation;
use crate::capabilities::package_store::{ExternalPluginSpec, PluginsSpec};
use crate::prelude::*;

mod entry_check;
mod write_plan;

#[cfg(test)]
mod tests;

/// How much of the new entry the plugin sees. A format that stores a file's
/// own header fields in its index reads them from here.
const PAYLOAD_HEAD_BYTES: u64 = 256;

/// One entry to replace, or to add when the archive has none of that name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ArchiveEdit<'a>
{
    pub entry: &'a str,
    /// The file whose bytes become the entry's.
    pub payload: &'a Path,
}

/// Where one entry's stored bytes lie in the archive.
#[derive(Clone, Debug, serde::Deserialize)]
pub(super) struct ListedEntry
{
    pub(super) name: String,
    pub(super) offset: u64,
    pub(super) length: u64,
    /// Whether those bytes are compressed or encrypted.
    #[serde(default)]
    pub(super) packed: bool,
}

/// The plugin's answer to `verify`.
#[derive(Debug, serde::Deserialize)]
pub(super) struct Listing
{
    valid: bool,
    pub(super) problems: Vec<String>,
    pub(super) entries: Vec<ListedEntry>,
}

/// An archive written with entries replaced or added.
pub(super) struct EditedArchive
{
    /// What became of each edit, in order.
    pub(super) edited: Vec<write_plan::PlannedEntry>,
    /// How many entries the new archive has.
    pub(super) entries: usize,
}

/// Write the archive with `edits` applied to `staged`, a new file. Of several
/// edits of one entry the last one counts.
/// The archive itself is only read. On failure `staged` is not left behind.
pub(crate) fn write_edited_archive(
    plugins: &PluginsSpec,
    archive: &Path,
    edits: &[ArchiveEdit<'_>],
    staged: &Path,
) -> Result<(), AppError>
{
    ArchiveReader::for_archive(plugins, archive)?.write_edited(archive, &last_of_each_entry(edits), staged)?;
    return Ok(());
}

/// The edits that count, in order: an entry that several files replace holds
/// the last of them.
fn last_of_each_entry<'a>(edits: &[ArchiveEdit<'a>]) -> Vec<ArchiveEdit<'a>>
{
    let mut decided = BTreeSet::new();
    let mut kept: Vec<ArchiveEdit<'a>> = edits
        .iter()
        .rev()
        .filter(|edit| return decided.insert(edit.entry.to_ascii_lowercase()))
        .copied()
        .collect();
    kept.reverse();
    return kept;
}

/// The plugin that reads an archive.
pub(super) struct ArchiveReader<'a>
{
    plugin: &'a ExternalPluginSpec,
}

impl<'a> ArchiveReader<'a>
{
    pub(super) const fn with_plugin(plugin: &'a ExternalPluginSpec) -> Self
    {
        return Self { plugin };
    }

    /// The plugin among `plugins` that claims the archive's extension.
    fn for_archive(plugins: &'a PluginsSpec, archive: &Path) -> Result<Self, AppError>
    {
        let extension = archive
            .extension()
            .and_then(|extension| return extension.to_str())
            .unwrap_or_default();
        let plugin = plugins.archive_plugin(extension)?.ok_or_else(|| {
            return AppError::Usage(format!(
                "no package of this game can rewrite {}: none lists `{extension}` in its plugin's `archive_extensions`",
                archive.display()
            ));
        })?;
        return Ok(Self { plugin });
    }

    /// Ask about one file, which is all the plugin is told of. It may read the
    /// folder that file lies in: an edited copy is not always beside its
    /// original.
    fn ask(&self, archive: &Path, mut request: serde_json::Value) -> Result<serde_json::Value, AppError>
    {
        let folder = std::path::absolute(crate::reporting::containing_directory(archive))
            .with_context(|| format!("resolve the folder of {}", archive.display()))?;
        let name = archive.file_name().unwrap_or_default();
        if let Some(fields) = request.as_object_mut()
        {
            fields.insert("root".to_string(), slash_text(&folder));
            fields.insert("path".to_string(), slash_text(&folder.join(name)));
        }
        let answer = CodecSet::invoke_plugin(
            self.plugin,
            &folder,
            PluginOperation::ArchiveFormat.id(),
            &request,
        )?;
        if let Some(reason) = answer.get("error").and_then(serde_json::Value::as_str)
        {
            return Err(AppError::Usage(format!("{}: {reason}", archive.display())));
        }
        return Ok(answer);
    }

    /// The archive's entries and what is wrong with it, as the plugin says.
    pub(super) fn listing(&self, archive: &Path) -> Result<Listing, AppError>
    {
        let answer = self.ask(archive, serde_json::json!({ "action": "verify" }))?;
        return serde_json::from_value(answer).map_err(|err| {
            return AppError::Usage(format!(
                "plugin `{}` returned an invalid listing of {}: {err}",
                self.plugin.id,
                archive.display()
            ));
        });
    }

    /// The archive's entries. An archive with a problem is refused: rewriting
    /// it would carry the damage on, or make it worse.
    pub(super) fn list(&self, archive: &Path) -> Result<Vec<ListedEntry>, AppError>
    {
        let listing = self.listing(archive)?;
        if !listing.valid || !listing.problems.is_empty()
        {
            let reason = listing.problems.first().map_or("its plugin gave no reason", String::as_str);
            return Err(AppError::Usage(format!(
                "{} is not a sound archive: {reason}",
                archive.display()
            )));
        }
        entry_check::check_listing(archive, &listing.entries)?;
        return Ok(listing.entries);
    }

    fn plan_replace(&self, archive: &Path, edits: &[ArchiveEdit<'_>]) -> Result<write_plan::WritePlan, AppError>
    {
        let edits: Vec<serde_json::Value> = edits
            .iter()
            .map(|edit| {
                let (length, head) = payload_facts(edit.payload)?;
                return Ok(serde_json::json!({
                    "entry": edit.entry,
                    "payload_bytes": length,
                    "payload_head_hex": CodecSet::encode_plugin_hex(&head),
                }));
            })
            .collect::<Result<_, AppError>>()?;
        return self.plan(archive, serde_json::json!({ "action": "plan_replace", "edits": edits }));
    }

    fn plan(&self, archive: &Path, request: serde_json::Value) -> Result<write_plan::WritePlan, AppError>
    {
        let answer = self.ask(archive, request)?;
        return write_plan::WritePlan::parse(&answer).map_err(|reason| {
            return AppError::Usage(format!(
                "plugin `{}` returned an invalid plan for {}: {reason}",
                self.plugin.id,
                archive.display()
            ));
        });
    }

    /// Write the archive with `edits`, one for each entry, to `staged`, a new
    /// file.
    pub(super) fn write_edited(
        &self,
        archive: &Path,
        edits: &[ArchiveEdit<'_>],
        staged: &Path,
    ) -> Result<EditedArchive, AppError>
    {
        let before = self.list(archive)?;
        let planned = self.plan_replace(archive, edits)?;
        let entries = self.write_checked(archive, &before, &planned, edits, staged, |rewrite| {
            return entry_check::check_edits(rewrite, edits, &planned.entries);
        })?;
        return Ok(EditedArchive { edited: planned.entries, entries });
    }

    /// Write the archive, which holds `before`, without `gone` to `staged`, a
    /// new file. Says how many entries are left.
    pub(super) fn write_without(
        &self,
        archive: &Path,
        before: &[ListedEntry],
        gone: &ListedEntry,
        staged: &Path,
    ) -> Result<usize, AppError>
    {
        let planned = self.plan(archive, serde_json::json!({ "action": "plan_remove", "entry": gone.name }))?;
        return self.write_checked(archive, before, &planned, &[], staged, |rewrite| {
            return entry_check::check_removal(rewrite, gone);
        });
    }

    /// Write a planned archive, have the plugin list it, and `check` it against
    /// the original. A file that does not pass is not left behind.
    fn write_checked(
        &self,
        archive: &Path,
        before: &[ListedEntry],
        planned: &write_plan::WritePlan,
        edits: &[ArchiveEdit<'_>],
        staged: &Path,
        check: impl Fn(&entry_check::Rewrite<'_>) -> Result<(), AppError>,
    ) -> Result<usize, AppError>
    {
        let written = write_plan::write(planned, archive, edits, staged).and_then(|()| {
            let after = self
                .list(staged)
                .map_err(|err| return err.context(format!("check the rewritten {}", archive.display())))?;
            check(&entry_check::Rewrite { archive, before, staged, after: &after })?;
            return Ok(after.len());
        });
        if written.is_err()
            && staged.exists()
            && let Err(cleanup) = fs::remove_file(staged)
        {
            log_warn!("could not remove the rejected archive {}: {cleanup}", staged.display());
        }
        return written;
    }
}

/// The payload's size and first bytes.
fn payload_facts(payload: &Path) -> Result<(u64, Vec<u8>), AppError>
{
    use std::io::Read;
    let describe = || return format!("read {}", payload.display());
    let file = fs::File::open(payload).with_context(describe)?;
    let length = file.metadata().with_context(describe)?.len();
    let mut head = Vec::new();
    file.take(PAYLOAD_HEAD_BYTES).read_to_end(&mut head).with_context(describe)?;
    return Ok((length, head));
}

fn slash_text(path: &Path) -> serde_json::Value
{
    return serde_json::Value::String(path.to_string_lossy().replace('\\', "/"));
}
