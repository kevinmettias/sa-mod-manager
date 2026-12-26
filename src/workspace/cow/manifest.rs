//! The environment manifest: its file entries and stat totals, the recipe digest, and reading and writing it.

// folder-organization: coherent: each file is one record, path, volume probe or stage of a copy-on-write environment's life, re-exported by the cow facade as one module; foldering them would split one build, refresh and verify pipeline

use sha2::{Digest, Sha256};
use crate::model::CowEntryKind;
use super::{Serialize, Deserialize, Path, fs, AppError, manifest_path, write_text_atomic, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES};

/// One file in a copy-on-write environment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CowEntry
{
    /// Path relative to the environment root, using forward slashes.
    pub(crate) path: String,
    /// How the file entered the environment: linked, cloned, copied or overlay.
    // typed-selection: kind
    pub(crate) kind: CowEntryKind,
    pub(crate) bytes: u64,
    pub(crate) modified_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nlink: Option<u64>,
    /// Present for overlay files, absent for base files (sized/dated instead).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mod_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CowStats
{
    /// How the base game's files entered the environment.
    #[serde(flatten)]
    pub(crate) base: BaseFileStatCounts,
    pub(crate) cloned_bytes: u64,
    pub(crate) overlay_files: usize,
    pub(crate) copied_bytes: u64,
}

/// Base-file totals by the way each file entered an environment: linked,
/// block-cloned (independent extents, shared blocks until written), or copied.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BaseFileStatCounts
{
    #[serde(rename = "base_files")]
    pub(crate) files: usize,
    #[serde(rename = "linked_base_files")]
    pub(crate) linked: usize,
    #[serde(rename = "cloned_base_files")]
    pub(crate) cloned: usize,
    #[serde(rename = "copied_base_files")]
    pub(crate) copied: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CowManifest
{
    pub(crate) version: u32,
    pub(crate) profile: String,
    pub(crate) install_root: String,
    pub(crate) environment_root: String,
    pub(crate) created_unix: u64,
    /// `profile_manifest_hash` at build time; absent in older manifests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile_hash: Option<String>,
    /// `profile_inputs_revision` at build time: every profile, mod config and
    /// ModLoader priority edit a run honours changes it. Absent in older
    /// manifests, which are judged by `profile_hash` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) inputs_revision: Option<String>,
    /// The installed game version record the environment was built against.
    /// A later change marks the environment stale; absent in older manifests
    /// and when no version has been recorded yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
    /// The recorded game's update generation at build time. The manager bumps
    /// it on every change it counts as a game update, including an exe or a
    /// Steam revalidation the version label above does not show. Absent in
    /// older manifests, which are judged by the label alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_generation: Option<u64>,
    /// True when the environment was built entirely from copies. Hardlinked
    /// base files share storage with the install, so an in-place write through
    /// the environment can reach the base; older manifests compute this from
    /// `stats.linked_base_files`. Mod files the package's strategy links share
    /// theirs with the library in the same way.
    #[serde(default)]
    pub(crate) write_isolated: bool,
    /// Stable digest of the environment's inputs (profile configuration, base
    /// file identities, overlay contents). Independent of build mode,
    /// timestamps and machine paths, so two builds from the same game version
    /// and mod set can be compared. Absent in older manifests.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) recipe_sha256: String,
    pub(crate) base: Vec<CowEntry>,
    pub(crate) overlay: Vec<CowEntry>,
    /// The deployment strategy that placed the overlay
    /// (`DeploymentExecution::identity`). Absent when it was plain copying, as
    /// in every manifest written before builds followed the strategy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) deployment_strategy: Option<String>,
    /// Archives the strategy put mod files into. Each also has an overlay
    /// entry with the edited file's own hash.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) edited_archives: Vec<super::archive_edits::CowEditedArchive>,
    pub(crate) stats: CowStats,
}

impl CowManifest
{
    /// Whether no file was linked: to the install for the game's own, or to
    /// the mod library by a strategy that links. A program that writes into a
    /// linked file through the environment changes the other name's file too.
    pub(super) fn is_free_of_links(&self) -> bool
    {
        return self.stats.base.linked == 0
            && self.overlay.iter().all(|entry| return entry.nlink.is_none());
    }
}

pub(super) fn relative_string(relative: &Path) -> String
{
    return relative
        .to_string_lossy()
        .replace('\\', "/");
}

pub(super) fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// `sha256:` plus a 64-character hex digest.
pub(super) const SHA256_LABELED_HEX_BYTES: usize = 71;

pub(super) fn write_manifest_file(
    game_root: &Path,
    profile_name: &str,
    manifest: &CowManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
    let manifest_path_value = manifest_path(game_root, profile_name);
    write_text_atomic(&manifest_path_value, &format!("{text}\n"))?;
    return Ok(());
}

/// The identity of a manifest path. The environment lives on a
/// case-insensitive file system, so `data/Mod.dat` and `data/mod.dat` are one
/// file: whichever entry wrote it last owns it.
pub(super) fn entry_key(path: &str) -> String
{
    return path.replace('\\', "/").to_lowercase();
}

/// A stable digest of what the environment is made of, not how it was built.
/// Sorted rows make it independent of directory iteration order; overlay
/// entries carry their content hash and mod id. Base entries use path and size
/// only: a copy records a hash and a link does not, and hashing a whole game
/// install at build time would cost more than the digest is worth. Build mode
/// (link/clone/copy) and timestamps are deliberately excluded.
pub(super) fn recipe_digest(
    profile_hash: Option<&str>,
    game_version: Option<&str>,
    base: &[CowEntry],
    overlay: &[CowEntry],
) -> String
{
    let mut rows: Vec<String> = Vec::new();
    if let Some(hash) = profile_hash
    {
        rows.push(format!("profile\t{hash}"));
    }
    if let Some(version) = game_version
    {
        rows.push(format!("game\t{version}"));
    }
    for entry in base
    {
        rows.push(format!("base\t{}\t{}", entry.path, entry.bytes));
    }
    for entry in overlay
    {
        rows.push(format!(
            "overlay\t{}\t{}\t{}\t{}\t{}",
            entry.path,
            entry.kind,
            entry.bytes,
            entry.sha256.as_deref().unwrap_or("-"),
            entry.mod_id.as_deref().unwrap_or("-")
        ));
    }
    rows.sort();
    let mut hasher = Sha256::new();
    hasher.update(b"sa-mod-manager environment recipe v1\n");
    for row in &rows
    {
        hasher.update(row.as_bytes());
        hasher.update(b"\n");
    }
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
    hex.push_str("sha256:");
    for byte in hasher.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}

pub(super) fn finalize_stats(manifest: &mut CowManifest)
{
    let linked_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Link)
        .count();
    let cloned_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Clone)
        .count();
    let cloned_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Clone)
        .map(|entry| entry.bytes)
        .sum();
    let copied_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Copy)
        .count();
    let base_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Copy)
        .map(|entry| entry.bytes)
        .sum();
    let overlay_files = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Overlay)
        .count();
    let overlay_bytes: u64 = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Overlay)
        .map(|entry| entry.bytes)
        .sum();
    manifest.stats = CowStats {
        base: BaseFileStatCounts {
            files: manifest.base.len(),
            linked: linked_base_files,
            cloned: cloned_base_files,
            copied: copied_base_files,
        },
        cloned_bytes,
        overlay_files,
        copied_bytes: base_bytes.saturating_add(overlay_bytes),
    };
}

pub(super) fn read_manifest(game_root: &Path, profile: &str) -> Result<Option<CowManifest>, AppError>
{
    let path = manifest_path(game_root, profile);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read environment manifest {}", path.display()))?;
    let manifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid environment manifest {}: {err}", path.display())))?;
    return Ok(Some(manifest));
}
