use crate::prelude::*;

/// How much fetched prose is kept for a summary and for a description.
const SUMMARY_CHARS: usize = 180;
const DESCRIPTION_CHARS: usize = 4000;
/// Prose-detection heuristics for a readme's first paragraphs.
const README_LINE_LIMIT: usize = 50;
const MIN_PROSE_CHARS: usize = 20;
const MIN_PARAGRAPH_LINES: usize = 6;
const MIN_DESCRIPTION_CHARS: usize = 30;
const MIN_WORD_CHARS: usize = 3;
const MIN_LONG_WORD_CHARS: usize = 4;
const MIN_PROSE_LINE_CHARS: usize = 3;
const MAX_PROSE_LINE_CHARS: usize = 90;
const MAX_TITLE_WORDS: usize = 12;
const MIN_PROSE_WORDS: usize = 4;
const PROSE_LETTER_PERCENT: usize = 75;
const ALPHANUMERIC_PERCENT: usize = 65;
const PERCENT_DENOMINATOR: usize = 100;
const MAX_DESCRIPTION_CHARS: usize = 400;
const SUSPICIOUS_CHAR_MULTIPLIER: usize = 4;
const LATIN1_EXTENDED_FIRST: u32 = 0xC0;
const LATIN1_EXTENDED_LAST: u32 = 0xFF;


#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ModDisplayFile
{
    version: u32,
    mods: BTreeMap<String, ModDisplayRecord>,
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

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DisplayBackfillReport
{
    pub(crate) updated: usize,
    pub(crate) skipped: usize,
    pub(crate) errors: Vec<String>,
}

/// One record per imported mod, each description up to 4000 characters, so
/// this file grows with the library and outgrows the 4 MiB control-file cap
/// long before a library is unusually large.
const MAX_DISPLAY_META_BYTES: u64 = 64 * 1024 * 1024;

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

/// Merge provider metadata, the mod's own config and the owner's overrides into
/// the value every surface renders.
pub(crate) fn effective_display(
    state_root: &Path,
    config: &ModConfigJson,
    record: Option<&ModDisplayRecord>,
    meta: Option<&ModMeta>,
) -> EffectiveDisplay
{
    let record = record.cloned().unwrap_or_default();
    let manual_title = meta
        .and_then(|meta| meta.display_name.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let record_title = record
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let config_title = config
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let (title, title_source) = if let Some(title) = manual_title
    {
        (title.to_string(), "manual".to_string())
    }
    else if let Some(title) = record_title
    {
        (title.to_string(), non_empty_source(&record.source_kind))
    }
    else if let Some(title) = config_title
    {
        (humanize_mod_name(title), "config".to_string())
    }
    else
    {
        (humanize_mod_name(&config.id), "derived".to_string())
    };
    let description = meta
        .and_then(|meta| meta.description.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            record
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        });
    let summary = meta
        .and_then(|meta| meta.summary.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            record
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        })
        .or_else(|| {
            description
                .as_deref()
                .map(|value| summarize_text(value, SUMMARY_CHARS))
                .filter(|value| !value.is_empty())
        });
    let author = meta
        .and_then(|meta| meta.author.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| record.author.clone());
    let version = record
        .version
        .clone()
        .or_else(|| config.release_version.clone());
    let page_url = record
        .page_url
        .clone()
        .or_else(|| config.update_source.as_ref().and_then(|source| source.page_url.clone()));
    let thumbnail_path = resolve_thumbnail_path(
        state_root,
        meta.and_then(|meta| meta.thumbnail.as_deref()),
        record.thumbnail.as_ref(),
    );
    return EffectiveDisplay {
        title,
        author,
        version,
        summary,
        description,
        page_url,
        thumbnail_path,
        title_source,
    };
}

fn non_empty_source(source: &str) -> String
{
    return if source.trim().is_empty() {
        "provider".to_string()
    } else {
        source.to_string()
    };
}

fn resolve_thumbnail_path(
    state_root: &Path,
    override_path: Option<&str>,
    record: Option<&DisplayThumbnail>,
) -> Option<PathBuf>
{
    if let Some(path) = override_path.map(str::trim).filter(|value| !value.is_empty())
    {
        let path = Path::new(path);
        return Some(if path.is_absolute() {
            path.to_path_buf()
        } else {
            state_root.join(path)
        });
    }
    let thumbnail = record?;
    let path = super::thumbnail::thumbnail_path(state_root, thumbnail);
    return path.is_file().then_some(path);
}

/// Build the offline record for one mod. Hosted records keep their title,
/// description and picture unless a field is missing; a local record is free to
/// improve from package metadata or a readme.
pub(crate) fn local_record(
    state_root: &Path,
    config: &ModConfigJson,
    existing: Option<&ModDisplayRecord>,
) -> ModDisplayRecord
{
pub(crate)     use super::readme_scan;
    let hosted = existing.is_some_and(|record| {
        matches!(record.source_kind.as_str(), "nexus" | "github")
    });
    let mut record = existing.cloned().unwrap_or_default();
    if !hosted
    {
        record.source_kind = "derived".to_string();
        record.local_only = true;
    }
    let source_root = config
        .source_root
        .clone()
        .filter(|path| path.is_dir())
        .or_else(|| config.package.is_dir().then(|| config.package.clone()));

    let mut readme_title = None;
    let mut readme_paragraph = None;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if let Some(root) = source_root.as_deref()
        && (!hosted
            || record.title.is_none()
            || record.description.is_none())
    {
        let documents = readme_scan::readme_documents(root);
        let chosen = documents
            .iter()
            .find(|(name, _)| name.to_lowercase().contains("readme"))
            .or_else(|| documents.first());
        if let Some((name, text)) = chosen
        {
            let document_text_value = document_text(name, text);
            let text = repair_mojibake(&document_text_value);
            readme_title = first_readme_title(&text);
            readme_paragraph = first_readme_paragraph(&text);
        }
    }

    if !hosted || record.title.is_none()
    {
        let metadata_name = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.name.as_deref())
            .map(str::trim)
            .find(|name| !name.is_empty())
            .map(str::to_string);
        let readme_title = readme_title.filter(|title| is_title_mod_id_match(title, &config.id));
        let title = metadata_name
            .clone()
            .or(readme_title)
            .unwrap_or_else(|| humanize_mod_name(&config.id));
        record.title = Some(title);
        if record.source_kind == "derived" && metadata_name.is_some()
        {
            record.source_kind = "package".to_string();
        }
        else if record.source_kind == "derived" && readme_paragraph.is_some()
        {
            record.source_kind = "readme".to_string();
        }
    }
    if !hosted || record.description.is_none()
    {
        let metadata_description = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.description.as_deref())
            .map(str::trim)
            .find(|description| {
                !description.is_empty()
                    && !is_instruction_shaped(&description.to_lowercase())
                    && !is_mojibake_shaped(description)
            })
            .map(str::to_string);
        record.description = metadata_description
            .clone()
            .or(readme_paragraph)
            .map(|description| summarize_text(&description, DESCRIPTION_CHARS))
            .filter(|description| {
                !description.is_empty()
                    && !is_instruction_shaped(&description.to_lowercase())
                    && !is_mojibake_shaped(description)
            });
    }
    if record.author.is_none()
    {
        let metadata_author = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.author.as_deref())
            .map(str::trim)
            .find(|author| !author.is_empty())
            .map(str::to_string);
        record.author = metadata_author;
    }
    if record.version.is_none()
    {
        let metadata_version = config
            .package_metadata
            .iter()
            .filter_map(|metadata| metadata.version.as_deref())
            .map(str::trim)
            .find(|version| !version.is_empty())
            .map(str::to_string);
        record.version = metadata_version.or_else(|| config.release_version.clone());
    }
    if !hosted || record.summary.is_none()
    {
        record.summary = record
            .description
            .as_deref()
            .map(|description| summarize_text(description, SUMMARY_CHARS))
            .filter(|summary| !summary.is_empty());
    }
    if record.page_url.is_none()
    {
        record.page_url = config
            .update_source
            .as_ref()
            .and_then(|source| source.page_url.clone());
    }
    if record.thumbnail.is_none()
        && let Some(root) = source_root.as_deref()
        && let Some(candidate) =
            super::thumbnail::find_thumbnail_candidate(root, &config.package_metadata)
        && let Ok(thumbnail) =
            super::thumbnail::cache_thumbnail_from_file(state_root, &config.id, &candidate, "package")
    {
        record.thumbnail = Some(thumbnail);
    }
    record.fetched_unix = unix_now();
    return record;
}

fn first_readme_title(text: &str) -> Option<String>
{
    for line in text.lines().take(README_LINE_LIMIT)
    {
        let line = line.trim().trim_start_matches('#').trim();
        if !is_readme_title_shaped(line)
        {
            continue;
        }
        return Some(line.to_string());
    }
    return None;
}

fn first_readme_paragraph(text: &str) -> Option<String>
{
    let mut paragraph: Vec<&str> = Vec::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            if !paragraph.is_empty()
            {
                break;
            }
            continue;
        }
        if !is_prose_shaped(trimmed, MIN_PROSE_CHARS)
        {
            if !paragraph.is_empty()
            {
                break;
            }
            continue;
        }
        let lower = trimmed.to_lowercase();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if is_instruction_shaped(&lower)
            || lower.starts_with("installation")
            || lower.starts_with("install")
            || lower.starts_with("how to")
            || lower.starts_with("requirements")
            || lower.starts_with("credits")
            || lower.starts_with("texturas")
            || lower.starts_with("authors")
            || lower.starts_with("version")
            || lower.starts_with("download")
        {
            if paragraph.is_empty()
            {
                continue;
            }
            break;
        }
        paragraph.push(trimmed);
        if paragraph.len() >= MIN_PARAGRAPH_LINES
        {
            break;
        }
    }
    let text = paragraph.join(" ");
    return if text.chars().count() >= MIN_DESCRIPTION_CHARS {
        Some(text)
    } else {
        None
    };
}
