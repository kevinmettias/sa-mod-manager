use crate::prelude::*;

/// User annotations for a single library mod (MO2's categories / color / notes):
/// freeform, separate from the mod's own `mod.json`, so they are the manager
/// user's organizational layer rather than the mod author's data. Stored keyed
/// by mod id in `.sa-mod-manager/mod_meta.json`.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub(crate) struct ModMeta
{
    /// User-assigned category names (freeform, e.g. "Vehicles", "Fixes").
    pub(crate) categories: Vec<String>,
    /// A color-label name from the manager's small preset palette, if set.
    pub(crate) color: Option<String>,
    /// A freeform note.
    pub(crate) note: String,
    /// Owner overrides for hosted/local presentation metadata. They take
    /// precedence over the provider cache and are never overwritten by a
    /// refresh.
    pub(crate) display_name: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    /// Cached image path (relative to the game state root) or an absolute path.
    pub(crate) thumbnail: Option<String>,
}

impl ModMeta
{
    /// True when there is nothing worth persisting for this mod.
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.categories.is_empty()
            && self.color.is_none()
            && self.note.trim().is_empty()
            && self
                .display_name
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
            && self
                .author
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
            && self
                .summary
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
            && self
                .description
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
            && self
                .thumbnail
                .as_deref()
                .is_none_or(|value| value.trim().is_empty());
    }
}

pub(crate) struct ModDisplayOverride<'a>
{
    pub(crate) display_name: Option<&'a str>,
    pub(crate) author: Option<&'a str>,
    pub(crate) summary: Option<&'a str>,
    pub(crate) description: Option<&'a str>,
    pub(crate) thumbnail: Option<&'a str>,
    pub(crate) clear: bool,
}

/// Persist the owner's presentation overrides for one mod. The provider cache
/// and `mod.json` are untouched; an empty/`--clear` value restores the resolved
/// provider/local metadata.
pub(crate) fn set_mod_display_override(
    game_root: &Path,
    mod_id: &str,
    request: ModDisplayOverride<'_>,
) -> Result<(), AppError>
{
    let state_root = state_directory(game_root);
    let mut meta = read_mod_meta(&state_root);
    let entry = meta.entry(mod_id.to_string()).or_default();
    if request.clear
    {
        entry.display_name = None;
        entry.author = None;
        entry.summary = None;
        entry.description = None;
        entry.thumbnail = None;
    }
    else
    {
        if let Some(value) = request.display_name
        {
            entry.display_name = non_empty(value);
        }
        if let Some(value) = request.author
        {
            entry.author = non_empty(value);
        }
        if let Some(value) = request.summary
        {
            entry.summary = non_empty(value);
        }
        if let Some(value) = request.description
        {
            entry.description = non_empty(value);
        }
        if let Some(value) = request.thumbnail
        {
            entry.thumbnail = non_empty(value);
        }
    }
    return write_mod_meta(&state_root, &meta);
}

fn non_empty(value: &str) -> Option<String>
{
    let trimmed = value.trim();
    return if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ModMetaFile
{
    version: u32,
    mods: BTreeMap<String, ModMeta>,
}

/// Read all per-mod annotations, or an empty map when none are saved / the file
/// is unreadable — annotations are optional and must never break loading.
pub(crate) fn read_mod_meta(state_root: &Path) -> BTreeMap<String, ModMeta>
{
    let Ok(text) = read_capped(&mod_meta_path(state_root), MAX_CONTROL_FILE_BYTES) else {
        return BTreeMap::new();
    };
    return serde_json::from_str::<ModMetaFile>(&text)
        .map(|file| file.mods)
        .unwrap_or_default();
}

/// Persist per-mod annotations, dropping entries that carry nothing so the file
/// stays tidy as mods are cleared back to defaults.
pub(crate) fn write_mod_meta(
    state_root: &Path,
    meta: &BTreeMap<String, ModMeta>,
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(game_root, "mod-meta", StateWriteKind::Routine)?;
    }
    ensure_mod_meta_replaceable(&mod_meta_path(state_root))?;
    fs::create_dir_all(state_root)
        .with_context(|| format!("create state directory {}", state_root.display()))?;
    let mods: BTreeMap<String, ModMeta> = meta
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let file = ModMetaFile { version: 1, mods };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Usage(format!("serialize mod metadata: {err}")))?;
    text.push('\n');
    let path = mod_meta_path(state_root);
    write_text_atomic(&path, &text).with_context(|| format!("write mod metadata {}", path.display()))?;
    return Ok(());
}

/// Refuse to replace a notes file this build cannot read. Reading it gave no
/// notes, so the caller's map lacks every mod it holds: writing would silently
/// drop the owner's notes, categories and overrides for all of them.
fn ensure_mod_meta_replaceable(path: &Path) -> Result<(), AppError>
{
    if !path.exists()
    {
        return Ok(());
    }
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    if let Err(err) = serde_json::from_str::<ModMetaFile>(&text)
    {
        return Err(AppError::Usage(format!(
            "mod notes {} cannot be read ({err}); fix it or move it aside \
             so saving does not overwrite the notes in it",
            path.display()
        )));
    }
    return Ok(());
}

pub(crate) fn mod_meta_path(state_root: &Path) -> PathBuf
{
    return state_root.join("mod_meta.json");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn mod_meta_round_trips_and_drops_empty()
    {
        let root = state_root("round_trip");
        let mut meta = BTreeMap::new();
        meta.insert(
            "imvehft".to_string(),
            ModMeta {
                categories: vec!["Vehicles".to_string()],
                color: Some("green".to_string()),
                note: "handling tweaks".to_string(),
                ..Default::default()
            },
        );
        // An all-default entry should not survive the write.
        meta.insert("empty".to_string(), ModMeta::default());

        write_mod_meta(&root, &meta)
            .expect("the test fixture is created before this assertion reads it");
        let read = read_mod_meta(&root);

        assert_eq!(read.len(), 1);
        let imvehft = read
            .get("imvehft")
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(imvehft.categories, vec!["Vehicles".to_string()]);
        assert_eq!(imvehft.color.as_deref(), Some("green"));
        assert_eq!(imvehft.note, "handling tweaks");
        assert!(!read.contains_key("empty"));
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn saving_one_mods_notes_never_replaces_a_notes_file_it_could_not_read()
    {
        // An unreadable notes file (a hand-edit typo, a newer build's format)
        // reads as no notes so annotations never break loading. Saving one
        // mod's override then wrote that empty map over every mod's notes.
        let game_root = state_root("unreadable");
        let state = state_directory(&game_root);
        fs::create_dir_all(&state).expect("the test fixture is created before this assertion reads it");
        let path = mod_meta_path(&state);
        let damaged = "{\"version\":1,\"mods\":{\"a\":{\"note\":\"keep me\"},}}";
        fs::write(&path, damaged).expect("the test fixture is created before this assertion reads it");

        let saved = set_mod_display_override(
            &game_root,
            "b",
            ModDisplayOverride {
                display_name: Some("B"),
                author: None,
                summary: None,
                description: None,
                thumbnail: None,
                clear: false,
            },
        );

        assert!(saved.is_err(), "the save is refused, not written over the notes");
        assert_eq!(
            fs::read_to_string(&path).expect("the test fixture is created before this assertion reads it"),
            damaged,
            "the notes file is left as it was"
        );
        fs::remove_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn missing_file_reads_as_empty()
    {
        let root = state_root("missing");
        assert!(read_mod_meta(&root).is_empty());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn state_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-meta-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }
}
