//! The `display_meta.json` cache of per-mod display records: its path, size cap, reading and guarded writing.

use super::{Serialize, Deserialize, BTreeMap, ModDisplayRecord, Path, PathBuf, read_capped, AppError, before_game_state_write, StateWriteKind, ErrorContext, fs, write_text_atomic};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ModDisplayFile
{
    pub(super) version: u32,
    pub(super) mods: BTreeMap<String, ModDisplayRecord>,
}

impl Default for ModDisplayFile
{
    fn default() -> Self
    {
        return Self {
            version: 1,
            mods: BTreeMap::new(),
        };
    }
}

/// One record per imported mod, each description up to 4000 characters, so
/// this file grows with the library and outgrows the 4 MiB control-file cap
/// long before a library is unusually large.
pub(super) const MAX_DISPLAY_META_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) fn display_meta_path(state_root: &Path) -> PathBuf
{
    return state_root.join("display_meta.json");
}

pub(crate) fn read_display_meta(state_root: &Path) -> BTreeMap<String, ModDisplayRecord>
{
    let Ok(text) = read_capped(&display_meta_path(state_root), MAX_DISPLAY_META_BYTES)
    else
    {
        return BTreeMap::new();
    };
    return serde_json::from_str::<ModDisplayFile>(&text)
        .map(|file| file.mods)
        .unwrap_or_default();
}

pub(crate) fn write_display_meta(
    state_root: &Path,
    mods: &BTreeMap<String, ModDisplayRecord>,
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(game_root, "display-meta", StateWriteKind::Routine)?;
    }
    crate::reporting::ensure_store_replaceable::<ModDisplayFile>(
        &display_meta_path(state_root),
        MAX_DISPLAY_META_BYTES,
        "display metadata",
    )?;
    fs::create_dir_all(state_root)
        .with_context(|| format!("create state directory {}", state_root.display()))?;
    let file = ModDisplayFile {
        version: 1,
        mods: mods.clone(),
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Usage(format!("serialize display metadata: {err}")))?;
    text.push('\n');
    let path = display_meta_path(state_root);
    write_text_atomic(&path, &text)
        .with_context(|| format!("write display metadata {}", path.display()))?;
    return Ok(());
}
