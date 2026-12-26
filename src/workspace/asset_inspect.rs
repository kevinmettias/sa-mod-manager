//! Package-plugin facade for IMG archive inspection and derived transformations.
//!
//! The `img_archive` plugin of the game an archive belongs to reads the archive
//! and plans each transformation; this host side performs the contained file
//! writes and verifies the derived file through the plugin.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::{PluginOperation, PluginScope, require_operation_plugin};
use crate::prelude::*;
use std::io::{Read, Seek, SeekFrom, Write};

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgEntry
{
    pub(crate) name: String,
    pub(crate) offset_sectors: u32,
    pub(crate) streaming_sectors: u16,
    pub(crate) archive_sectors: u16,
    pub(crate) bytes: u64,
    pub(crate) out_of_bounds: bool,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgInfo
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: u32,
    pub(crate) total_entry_bytes: u64,
    pub(crate) out_of_bounds: u32,
    pub(crate) matched: usize,
    pub(crate) listed: usize,
    #[serde(default)]
    pub(crate) filter: Option<String>,
    pub(crate) sample: Vec<ImgEntry>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgEntryReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) entry: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgTransformReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) entry: String,
    pub(crate) replaced: bool,
    pub(crate) entries: u32,
    pub(crate) payload_bytes: u64,
    pub(crate) payload_sha256: String,
    pub(crate) sectors: u16,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgRemoveReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) entry: String,
    pub(crate) entries: u32,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ImgVerification
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: usize,
    pub(crate) valid: bool,
    #[serde(default)]
    pub(crate) out_of_bounds: Vec<String>,
    #[serde(default)]
    pub(crate) empty_names: Vec<usize>,
    #[serde(default)]
    pub(crate) duplicate_names: Vec<String>,
    #[serde(default)]
    pub(crate) overlaps: Vec<String>,
    #[serde(default)]
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct PlanSegment
{
    kind: String,
    offset: u64,
    length: u64,
}

fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

fn path_text(path: &Path) -> String
{
    return path.to_string_lossy().to_string();
}

/// The archive plugin of the game an archive belongs to. One archive is read,
/// planned and verified by the same plugin.
struct ArchivePlugin
{
    plugin: ExternalPluginSpec,
}

/// How to take one entry out of an archive.
#[derive(Debug, serde::Deserialize)]
struct ExtractPlan
{
    offset: u64,
    length: u64,
    entry: String,
}

/// What an archive holds once a planned change is applied. The bytes to write
/// are read from the same answer by `write_plan`.
#[derive(Debug, serde::Deserialize)]
struct ChangeSummary
{
    entry: String,
    entries: u32,
    #[serde(default)]
    replaced: bool,
    #[serde(default)]
    sectors: u16,
}

impl ArchivePlugin
{
    /// The plugin of the game installed at `game`, or of the game the archive
    /// belongs to when none is named.
    fn for_archive(archive: &Path, game: Option<&Path>) -> Result<Self, AppError>
    {
        let plugin = require_operation_plugin(
            PluginScope::for_archive(archive, game),
            PluginOperation::ImgArchive,
            "the IMG archive plugin",
        )?;
        return Ok(Self { plugin });
    }

    fn invoke(
        &self,
        install_root: &Path,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, AppError>
    {
        let response = CodecSet::invoke_plugin(
            &self.plugin,
            install_root,
            PluginOperation::ImgArchive.id(),
            &payload,
        )?;
        if let Some(error) = response.get("error").and_then(serde_json::Value::as_str)
        {
            return Err(AppError::Usage(error.to_string()));
        }
        return Ok(response);
    }
}

fn decode_response<T: serde::de::DeserializeOwned>(
    response: serde_json::Value,
) -> Result<T, AppError>
{
    return serde_json::from_value(response)
        .map_err(|err| return AppError::Usage(format!("IMG archive plugin returned invalid data: {err}")));
}

fn absolute_path(path: &Path) -> PathBuf
{
    if path.is_absolute()
    {
        return path.to_path_buf();
    }
    return std::path::absolute(path).unwrap_or_else(|_| return path.to_path_buf());
}

fn new_output_path(source: &Path, output: &Path) -> Result<PathBuf, AppError>
{
    let output = absolute_path(output);
    if output.exists()
    {
        return Err(AppError::Usage(format!(
            "derived IMG output already exists: {}; refusing to overwrite it",
            output.display()
        )));
    }
    let parent = output.parent().ok_or_else(|| {
        return AppError::Usage(format!(
            "derived IMG output has no parent directory: {}",
            output.display()
        ));
    })?;
    if !parent.is_dir()
    {
        return Err(AppError::Usage(format!(
            "derived IMG output directory does not exist: {}",
            parent.display()
        )));
    }
    let name = output.file_name().ok_or_else(|| {
        return AppError::Usage(format!(
            "derived IMG output has no file name: {}",
            output.display()
        ));
    })?;
    let source_canonical = fs::canonicalize(source).unwrap_or_else(|_| return source.to_path_buf());
    let absolute = fs::canonicalize(parent)
        .map(|parent| return parent.join(name))
        .map_err(|err| {
            return AppError::Usage(format!(
                "resolve derived IMG directory {}: {err}",
                parent.display()
            ));
        })?;
    if absolute == source_canonical
    {
        return Err(AppError::Usage(format!(
            "refusing to write a derived IMG over its source {}",
            source.display()
        )));
    }
    return Ok(absolute);
}

fn temporary_sibling(output: &Path) -> PathBuf
{
    let name = output
        .file_name()
        .and_then(|name| return name.to_str())
        .unwrap_or("image");
    let stamp = unix_now();
    return output.with_file_name(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        stamp
    ));
}

fn canonical_path(path: &Path) -> PathBuf
{
    let absolute = absolute_path(path);
    let Some(parent) = absolute.parent() else
    {
        return absolute;
    };
    let Some(name) = absolute.file_name() else
    {
        return fs::canonicalize(&absolute).unwrap_or(absolute);
    };
    if let Ok(canonical_parent) = fs::canonicalize(parent)
    {
        return canonical_parent.join(name);
    }
    return absolute;
}

fn common_root(paths: &[&Path]) -> Result<PathBuf, AppError>
{
    let mut parents: Vec<PathBuf> = Vec::new();
    for path in paths
    {
        let absolute = absolute_path(path);
        let parent = absolute
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| return absolute.clone());
        parents.push(parent);
    }
    let first = parents.first().cloned().unwrap_or_else(|| return PathBuf::from("."));
    let mut root = first;
    for parent in &parents
    {
        while !parent.starts_with(&root)
        {
            let Some(next) = root.parent() else
            {
                return Err(AppError::Usage(
                    "IMG archive inputs do not share a common directory root".to_string(),
                ));
            };
            if next == root
            {
                return Err(AppError::Usage(
                    "IMG archive inputs do not share a common directory root".to_string(),
                ));
            }
            root = next.to_path_buf();
        }
    }
    return Ok(root);
}

fn copy_range(
    input: &mut fs::File,
    output: &mut fs::File,
    offset: u64,
    length: u64,
) -> Result<(), AppError>
{
    input.seek(SeekFrom::Start(offset))?;
    let mut remaining = length;
    let mut buffer = vec![0u8; 1024 * 1024];
    while remaining > 0
    {
        let take = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(0);
        let Some(chunk) = buffer.get_mut(..take) else
        {
            break;
        };
        input.read_exact(chunk)?;
        output.write_all(chunk)?;
        remaining = remaining.saturating_sub(take as u64);
    }
    return Ok(());
}

fn write_zeroes(output: &mut fs::File, mut length: u64) -> Result<(), AppError>
{
    let zeroes = [0u8; 65536];
    while length > 0
    {
        let take = usize::try_from(length.min(zeroes.len() as u64)).unwrap_or(0);
        let Some(chunk) = zeroes.get(..take) else
        {
            break;
        };
        output.write_all(chunk)?;
        length = length.saturating_sub(take as u64);
    }
    return Ok(());
}

fn write_plan(
    source: &Path,
    payload: Option<&Path>,
    output: &Path,
    response: &serde_json::Value,
) -> Result<(), AppError>
{
    let prefix_text = response
        .get("prefix_hex")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| return AppError::Usage("IMG plugin plan is missing `prefix_hex`".to_string()))?;
    let prefix = CodecSet::decode_plugin_hex(prefix_text).map_err(AppError::Usage)?;
    let segments: Vec<PlanSegment> = serde_json::from_value(
        response.get("segments").cloned().unwrap_or_default(),
    )
    .map_err(|err| return AppError::Usage(format!("IMG plugin returned invalid plan: {err}")))?;
    let temporary = temporary_sibling(output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let mut payload_file = match payload
        {
            Some(path) => Some(fs::File::open(path)?),
            None => None,
        };
        let mut writer = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        writer.write_all(&prefix)?;
        for segment in segments
        {
            match segment.kind.as_str()
            {
                "source" => copy_range(&mut source_file, &mut writer, segment.offset, segment.length)?,
                "payload" =>
                {
                    let Some(file) = payload_file.as_mut() else
                    {
                        return Err(AppError::Usage("IMG plan references a missing payload".to_string()));
                    };
                    copy_range(file, &mut writer, segment.offset, segment.length)?;
                }
                "zero" => write_zeroes(&mut writer, segment.length)?,
                other =>
                {
                    return Err(AppError::Usage(format!("unknown IMG plan segment `{other}`")));
                }
            }
        }
        writer.flush()?;
        writer.sync_all()?;
        return Ok(());
    })();
    if let Err(error) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    fs::rename(&temporary, output)?;
    return Ok(());
}

pub(crate) fn inspect_img_archive(
    path: &Path,
    game: Option<&Path>,
    limit: usize,
    filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    let plugin = ArchivePlugin::for_archive(path, game)?;
    let root = crate::reporting::containing_directory(path);
    let response = plugin.invoke(
        root,
        serde_json::json!({
            "action": "inspect",
            "root": slash_path(root),
            "path": slash_path(path),
            "limit": limit,
            "filter": filter,
        }),
    )?;
    let mut info: ImgInfo = decode_response(response)?;
    info.file = path_text(path);
    return Ok(info);
}

fn copy_from_source(
    source: &Path,
    offset: u64,
    length: u64,
    output_path: &Path,
) -> Result<(), AppError>
{
    let output = new_output_path(source, output_path)?;
    let temporary = temporary_sibling(&output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let mut output_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        copy_range(&mut source_file, &mut output_file, offset, length)?;
        output_file.flush()?;
        output_file.sync_all()?;
        return Ok(());
    })();
    if let Err(error) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    fs::rename(&temporary, &output)?;
    return Ok(());
}

pub(crate) fn extract_img_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    let plugin = ArchivePlugin::for_archive(source, game)?;
    let root = crate::reporting::containing_directory(source);
    let response = plugin.invoke(
        root,
        serde_json::json!({
            "action": "plan_extract",
            "root": slash_path(root),
            "path": slash_path(source),
            "entry": entry_name,
        }),
    )?;
    let ExtractPlan { offset, length, entry } = decode_response(response)?;
    let output_abs = new_output_path(source, output)?;
    copy_from_source(source, offset, length, &output_abs)?;
    let sha256 = sa_mod_manager_content_identity::sha256_file(&output_abs)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", output_abs.display())))?;
    let actual_size = fs::metadata(&output_abs).map(|meta| return meta.len()).unwrap_or(0);
    if actual_size != length
    {
        let _ = fs::remove_file(&output_abs);
        return Err(AppError::Tool(format!(
            "extracted IMG entry `{entry}` does not match its source bytes; the derived file was removed"
        )));
    }
    return Ok(ImgEntryReport {
        source: path_text(source),
        output: path_text(&output_abs),
        entry,
        bytes: length,
        sha256,
    });
}

pub(crate) fn replace_img_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    payload_path: &Path,
    output: &Path,
) -> Result<ImgTransformReport, AppError>
{
    let plugin = ArchivePlugin::for_archive(source, game)?;
    let output_abs = new_output_path(source, output)?;
    let canonical_source = canonical_path(source);
    let canonical_payload = canonical_path(payload_path);
    let payload_bytes = fs::metadata(payload_path)
        .map_err(|err| return AppError::Usage(format!("read IMG replacement payload {}: {err}", payload_path.display())))?
        .len();
    let payload_sha256 = sa_mod_manager_content_identity::sha256_file(payload_path)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", payload_path.display())))?;
    let root = common_root(&[&canonical_source, &output_abs, &canonical_payload])?;
    let response = plugin.invoke(
        &root,
        serde_json::json!({
            "action": "plan_replace",
            "root": slash_path(&root),
            "path": slash_path(&canonical_source),
            "entry": entry_name,
            "payload_bytes": payload_bytes,
        }),
    )?;
    let ChangeSummary { entry, entries, replaced, sectors } = decode_response(response.clone())?;
    let source_sha256 = sa_mod_manager_content_identity::sha256_file(source)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", source.display())))?;
    write_plan(&canonical_source, Some(&canonical_payload), &output_abs, &response)?;
    let source_now = sa_mod_manager_content_identity::sha256_file(source)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", source.display())))?;
    if source_now != source_sha256
    {
        return Err(AppError::Tool(format!(
            "source IMG {} changed during the transform; the source was not written by this operation",
            source.display()
        )));
    }
    let verify = plugin.invoke(
        &root,
        serde_json::json!({
            "action": "verify_replace",
            "root": slash_path(&root),
            "source": slash_path(&canonical_source),
            "output": slash_path(&output_abs),
            "entry": &entry,
            "payload_bytes": payload_bytes,
            "payload_sha256": payload_sha256,
        }),
    );
    if let Err(error) = verify
    {
        let _ = fs::remove_file(&output_abs);
        return Err(error);
    }
    return Ok(ImgTransformReport {
        source: path_text(source),
        output: path_text(&output_abs),
        source_sha256,
        output_sha256: sa_mod_manager_content_identity::sha256_file(&output_abs)
            .map_err(|err| return AppError::Usage(format!("hash {}: {err}", output_abs.display())))?,
        entry,
        replaced,
        entries,
        payload_bytes,
        payload_sha256,
        sectors,
    });
}

pub(crate) fn remove_img_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    output: &Path,
) -> Result<ImgRemoveReport, AppError>
{
    let plugin = ArchivePlugin::for_archive(source, game)?;
    let output_abs = new_output_path(source, output)?;
    let canonical_source = canonical_path(source);
    let root = common_root(&[&canonical_source, &output_abs])?;
    let response = plugin.invoke(
        &root,
        serde_json::json!({
            "action": "plan_remove",
            "root": slash_path(&root),
            "path": slash_path(&canonical_source),
            "entry": entry_name,
        }),
    )?;
    let ChangeSummary { entry, entries, .. } = decode_response(response.clone())?;
    let source_sha256 = sa_mod_manager_content_identity::sha256_file(source)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", source.display())))?;
    write_plan(&canonical_source, None, &output_abs, &response)?;
    let source_now = sa_mod_manager_content_identity::sha256_file(source)
        .map_err(|err| return AppError::Usage(format!("hash {}: {err}", source.display())))?;
    if source_now != source_sha256
    {
        return Err(AppError::Tool(format!(
            "source IMG {} changed during the transform; the source was not written by this operation",
            source.display()
        )));
    }
    let verify = plugin.invoke(
        &root,
        serde_json::json!({
            "action": "verify_remove",
            "root": slash_path(&root),
            "source": slash_path(&canonical_source),
            "output": slash_path(&output_abs),
            "entry": &entry,
        }),
    );
    if let Err(error) = verify
    {
        let _ = fs::remove_file(&output_abs);
        return Err(error);
    }
    return Ok(ImgRemoveReport {
        source: path_text(source),
        output: path_text(&output_abs),
        source_sha256,
        output_sha256: sa_mod_manager_content_identity::sha256_file(&output_abs)
            .map_err(|err| return AppError::Usage(format!("hash {}: {err}", output_abs.display())))?,
        entry,
        entries,
    });
}

pub(crate) fn verify_img_archive(
    path: &Path,
    game: Option<&Path>,
) -> Result<ImgVerification, AppError>
{
    let plugin = ArchivePlugin::for_archive(path, game)?;
    let root = crate::reporting::containing_directory(path);
    let response = plugin.invoke(
        root,
        serde_json::json!({
            "action": "verify",
            "root": slash_path(root),
            "path": slash_path(path),
        }),
    )?;
    let mut verification: ImgVerification = decode_response(response)?;
    verification.file = path_text(path);
    return Ok(verification);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sample_archive() -> Vec<u8>
    {
        const SECTOR_BYTES: usize = 2048;
        const NAME_BYTES: usize = 24;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"VER2");
        bytes.extend_from_slice(&2u32.to_le_bytes());
        for (first_sector, name) in [(1u32, "A.txt"), (2, "B.txt")]
        {
            let mut name = name.as_bytes().to_vec();
            name.resize(NAME_BYTES, 0);
            bytes.extend_from_slice(&first_sector.to_le_bytes());
            bytes.extend_from_slice(&1u16.to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes());
            bytes.extend_from_slice(&name);
        }
        bytes.resize(SECTOR_BYTES, 0);
        bytes.extend_from_slice(b"AAAA");
        bytes.resize(SECTOR_BYTES * 2, 0);
        bytes.extend_from_slice(b"BBBB");
        bytes.resize(SECTOR_BYTES * 3, 0);
        return bytes;
    }

    #[test]
    fn img_archive_plugin_inspects_transforms_and_extracts()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-plugin-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create fixture root");
        let source = root.join("gta3.img");
        fs::write(&source, sample_archive()).expect("write archive");
        let info = inspect_img_archive(&source, None, 10, None).expect("inspect archive");
        assert_eq!(info.entries, 2);
        assert_eq!(info.file, path_text(&source));
        let verification = verify_img_archive(&source, None).expect("verify archive");
        assert!(verification.valid);
        let extracted = root.join("A.bin");
        let report = extract_img_entry(&source, None, "A.txt", &extracted).expect("extract entry");
        assert_eq!(report.bytes, 2048);
        assert_eq!(fs::read(&extracted).expect("read extracted").get(..4), Some(b"AAAA".as_slice()));
        let payload = root.join("payload.bin");
        fs::write(&payload, b"NEW").expect("write payload");
        let replaced = root.join("replaced.img");
        let transform =
            replace_img_entry(&source, None, "A.txt", &payload, &replaced).expect("replace");
        assert!(transform.replaced);
        assert_eq!(transform.sectors, 1);
        let after =
            inspect_img_archive(&replaced, None, 10, Some("a.txt")).expect("inspect replaced");
        assert_eq!(after.sample.len(), 1);
        let bytes = fs::read(&replaced).expect("read replaced");
        assert_eq!(bytes.get(2048..2051), Some(b"NEW".as_slice()));
        let removed = root.join("removed.img");
        let removal = remove_img_entry(&source, None, "B.txt", &removed).expect("remove");
        assert_eq!(removal.entries, 1);
        let after = inspect_img_archive(&removed, None, 10, None).expect("inspect removed");
        assert_eq!(after.entries, 1);
        fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
