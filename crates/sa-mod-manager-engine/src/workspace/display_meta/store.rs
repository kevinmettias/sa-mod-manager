//! The `display_meta.json` cache of per-mod display records: its path, size cap, reading and guarded writing.

use super::{Serialize, Deserialize, BTreeMap, ModDisplayRecord, Path, PathBuf, read_capped, AppError, before_game_state_write, StateWriteKind, ErrorContext, fs, state_directory, write_text_atomic};

/// The rules by which names and descriptions are found in readmes. A file of an
/// older number was filled by older rules; raise it when they get better.
const NAME_RULES: u32 = 2;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ModDisplayFile
{
    /// The number of the rules that every record in it was made by.
    pub(super) version: u32,
    pub(super) mods: BTreeMap<String, ModDisplayRecord>,
}

impl Default for ModDisplayFile
{
    fn default() -> Self
    {
        return Self {
            version: NAME_RULES,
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

pub fn read_display_meta(state_root: &Path) -> BTreeMap<String, ModDisplayRecord>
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

/// The number alone, without the records it stands for.
#[derive(Deserialize)]
struct NumberedRules
{
    version: u32,
}

/// The rules that a file of names was filled by; none without one that can be read.
fn stored_rules(state_root: &Path) -> Option<u32>
{
    let text = read_capped(&display_meta_path(state_root), MAX_DISPLAY_META_BYTES).ok()?;
    return serde_json::from_str::<NumberedRules>(&text).ok().map(|rules| return rules.version);
}

/// Whether the names and descriptions of a game's mods were found by older rules
/// than those of this program.
pub fn are_names_outdated(game_root: &Path) -> bool
{
    return stored_rules(&state_directory(game_root)).is_some_and(|rules| return rules < NAME_RULES);
}

/// Write some records anew. The others stay as they were made, and so does the
/// number of their rules.
pub(crate) fn write_display_meta(state_root: &Path, mods: &BTreeMap<String, ModDisplayRecord>) -> Result<(), AppError>
{
    return write_records(state_root, mods, stored_rules(state_root).unwrap_or(NAME_RULES));
}

/// Write records that were all made by the rules of this program.
pub(super) fn write_renewed_display_meta(state_root: &Path, mods: &BTreeMap<String, ModDisplayRecord>) -> Result<(), AppError>
{
    return write_records(state_root, mods, NAME_RULES);
}

fn write_records(state_root: &Path, mods: &BTreeMap<String, ModDisplayRecord>, rules: u32) -> Result<(), AppError>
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
        version: rules,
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
