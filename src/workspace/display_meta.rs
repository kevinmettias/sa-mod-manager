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

/// A readme heading from an unrelated section ("White Vest", "Pack: Firefly")
/// is worse than the archive's own name. Keep it only when it shares a
/// meaningful word with the generated id, which is derived from the package
/// the owner actually downloaded.
fn is_title_mod_id_match(title: &str, mod_id: &str) -> bool
{
    let id = humanize_mod_name(mod_id).to_lowercase();
    let title = title.to_lowercase();
    return title
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.len() >= MIN_WORD_CHARS)
        .any(|word| id.contains(word))
        || id
            .split_whitespace()
            .filter(|word| word.len() >= MIN_LONG_WORD_CHARS)
            .any(|word| title.contains(word));
}

fn is_readme_title_shaped(line: &str) -> bool
{
    let count = line.chars().count();
    if !(MIN_PROSE_LINE_CHARS..=MAX_PROSE_LINE_CHARS).contains(&count)
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || line.chars().next().is_none_or(|first| !first.is_uppercase())
    {
        return false;
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    if !(1..=MAX_TITLE_WORDS).contains(&words.len())
    {
        return false;
    }
    let alphanumeric = line
        .chars()
        .filter(|character| character.is_alphanumeric())
        .count();
    if alphanumeric + line.chars().filter(|character| character.is_whitespace()).count()
        < (count * PROSE_LETTER_PERCENT) / PERCENT_DENOMINATOR
    {
        return false;
    }
    let lower = line.to_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("://")
        || lower.contains("http")
        || lower.contains('=')
        || lower.contains("-----")
        || lower.contains("install")
        || lower.contains("how to")
        || lower.contains("what is")
        || lower.contains("requirements")
        || lower.contains("changelog")
        || lower.contains("credits")
        || lower.contains("autor")
        || lower.contains("author")
        || lower.contains("benutzer")
        || lower.contains("visa")
        || lower.contains("ignore any step")
        || lower.contains("instruction")
        || lower.contains("play with")
        || lower.contains("you can")
        || lower.contains("you need")
        || lower.contains("if you")
        || lower.contains("attention")
        || lower.contains("just by")
        || lower.contains('\\')
        || lower.contains(".ipl")
        || lower.contains(".ide")
        || lower.contains(".dat")
        || lower.contains("folder")
        || lower.starts_with("you ")
        || lower.starts_with("attention")
        || lower.starts_with("note ")
        || lower.starts_with("please ")
        || lower.starts_with("if ")
        || lower.starts_with("this ")
        || lower.contains("webmoney")
        || lower.contains("wmz")
        || lower.contains("donation")
        || lower.contains("paypal")
        || lower.contains("qiwi")
        || lower.starts_with("use ")
        || lower.ends_with(':')
        || lower.starts_with("version")
        || lower.starts_with("author")
        || lower.starts_with("other ")
        || lower.starts_with("credits")
        || lower.starts_with("your ")
        || lower.starts_with("der ")
        || lower.starts_with("auf der ")
        || is_instruction_shaped(&lower)
        || is_mojibake_shaped(line)
    {
        return false;
    }
    // Card numbers, timestamps and other digit dumps are not names.
    if words
        .iter()
        .filter(|word| word.chars().all(|character| character.is_ascii_digit()))
        .count()
        >= MIN_PROSE_LINE_CHARS
    {
        return false;
    }
    return true;
}

fn is_instruction_shaped(lower: &str) -> bool
{
    let trimmed = lower.trim_start();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if trimmed.starts_with("1)")
        || trimmed.starts_with("1.")
        || trimmed.starts_with("2)")
        || trimmed.starts_with("3)")
        || trimmed.starts_with("drag and drop")
        || trimmed.starts_with("put ")
        || trimmed.starts_with("copy ")
        || trimmed.starts_with("extract ")
        || trimmed.starts_with("open ")
        || trimmed.starts_with("run ")
        || trimmed.starts_with("go to")
        || trimmed.starts_with("navigate")
        || trimmed.starts_with("step ")
        || trimmed.starts_with("if you")
        || trimmed.contains("instruction")
        || trimmed.contains("инструкция")
        || trimmed.contains("пошаговая")
        || trimmed.starts_with("don't ")
        || trimmed.starts_with("do not ")
        || trimmed.starts_with("author")
        || trimmed.starts_with("other ")
        || trimmed.starts_with("seite des autors")
        || trimmed.starts_with("der autor")
        || trimmed.starts_with("author:")
    {
        return true;
    }
    return false;
}

/// cp1251/UTF-8 mix-ups show up as runs of Latin-1 supplement characters
/// (`Ã`, `Ã‘`, `Ãƒ`) rather than real Cyrillic or accented words.
fn is_mojibake_shaped(line: &str) -> bool
{
    let count = line.chars().count();
    if count == 0
    {
        return false;
    }
    let suspicious = line
        .chars()
        .filter(|character| matches!(*character as u32, LATIN1_EXTENDED_FIRST..=LATIN1_EXTENDED_LAST))
        .count();
    return suspicious * SUSPICIOUS_CHAR_MULTIPLIER > count;
}

/// Readmes are full of ASCII banners, separator rules, file lists and install
/// recipes. A line earns a place in the description only when it is mostly
/// words, has several of them, and does not read like a command or a URL.
fn is_prose_shaped(line: &str, minimum_chars: usize) -> bool
{
    let count = line.chars().count();
    if count < minimum_chars || count > MAX_DESCRIPTION_CHARS
    {
        return false;
    }
    let alphanumeric = line
        .chars()
        .filter(|character| character.is_alphanumeric())
        .count();
    let whitespace = line.chars().filter(|character| character.is_whitespace()).count();
    if alphanumeric + whitespace < (count * ALPHANUMERIC_PERCENT) / PERCENT_DENOMINATOR
    {
        return false;
    }
    let words = line.split_whitespace().count();
    if words < MIN_PROSE_WORDS
    {
        return false;
    }
    let lower = line.to_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("://")
        || lower.contains("youtube.com")
        || lower.contains("sharemods")
        || lower.contains("webmoney")
        || lower.contains("wmz")
        || lower.contains("visa")
        || lower.contains("donation")
        || lower.contains("paypal")
        || lower.contains("qiwi")
        || lower.contains(".asi")
        || lower.contains(".dll")
        || lower.contains("modloader\\")
        || lower.contains("modloader/")
    {
        return false;
    }
    let first = line.chars().next().unwrap_or(' ');
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !first.is_alphanumeric() && first != '"' && first != '\''
    {
        return false;
    }
    return true;
}

/// Fill missing local fields for every library mod in one pass and write the
/// cache once. Network enrichment is a separate step so this stays offline.
pub(crate) fn backfill_display_metadata(
    game_root: &Path,
) -> Result<DisplayBackfillReport, AppError>
{
    let state_root = state_directory(game_root);
    let mods_root = state_root.join("mods");
    let mut records = read_display_meta(&state_root);
    let mut report = DisplayBackfillReport::default();
    if !mods_root.is_dir()
    {
        return Ok(report);
    }
    let mut live_ids = BTreeSet::new();
    for entry in fs::read_dir(&mods_root)?
    {
        let path = entry?.path().join("mod.json");
        if !path.is_file()
        {
            continue;
        }
        let config = match read_mod_config_json(&path)
                     {
            Ok(config) => config,
            Err(err) =>
            {
                report.errors.push(format!("{}: {err}", path.display()));
                continue;
            }
                     };
        live_ids.insert(config.id.clone());
        let record = local_record(&state_root, &config, records.get(&config.id));
        records.insert(config.id.clone(), record);
        report.updated += 1;
    }
    let stale: Vec<String> = records
        .keys()
        .filter(|id| !live_ids.contains(*id))
        .cloned()
        .collect();
    for id in stale
    {
        records.remove(&id);
        report.skipped += 1;
    }
    write_display_meta(&state_root, &records)?;
    return Ok(report);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the display record set under judgment is what these name.
    const SAMPLE_RECORD_COUNT: usize = 1200;

    #[test]
    fn effective_display_prefers_manual_then_provider_then_config()
    {
        let root = state_root_fixture("effective");
        let config = ModConfigJson {
            id: "1490184569_ragdollphysics".to_string(),
            name: Some("1490184569 ragdollphysics".to_string()),
            package: PathBuf::from("x.rar"),
            release_version: Some("1.0".to_string()),
            ..ModConfigJson::default()
        };
        let record = ModDisplayRecord {
            title: Some("Ragdoll Physics".to_string()),
            summary: Some("Makes bodies ragdoll.".to_string()),
            source_kind: "nexus".to_string(),
            ..Default::default()
        };
        let display = effective_display(&root, &config, Some(&record), None);
        assert_eq!(display.title, "Ragdoll Physics");
        assert_eq!(display.summary.as_deref(), Some("Makes bodies ragdoll."));
        assert_eq!(display.title_source, "nexus");

        let meta = ModMeta {
            display_name: Some("My Ragdoll".to_string()),
            ..Default::default()
        };
        let display = effective_display(&root, &config, Some(&record), Some(&meta));
        assert_eq!(display.title, "My Ragdoll");
        assert_eq!(display.title_source, "manual");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn local_record_uses_package_metadata_and_readme()
    {
        let root = state_root_fixture("local");
        let source = root.join("source");
        fs::create_dir_all(&source).expect("create source");
        fs::write(
            source.join("readme.txt"),
            "Ragdoll Physics\n\nA physics overhaul for San Andreas that makes bodies react.\n",
        )
        .expect("write readme");
        let config = ModConfigJson {
            id: "1490184569_ragdollphysics".to_string(),
            package: source.clone(),
            source_root: Some(source),
            ..ModConfigJson::default()
        };
        let record = local_record(&root, &config, None);
        assert_eq!(record.title.as_deref(), Some("Ragdoll Physics"));
        assert!(record.description.as_deref().is_some_and(|text| text.contains("physics overhaul")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_russian_instruction_heading_is_not_the_description()
    {
        let root = state_root_fixture("russian-instruction");
        let source = root.join("source");
        fs::create_dir_all(&source).expect("create source");
        fs::write(
            source.join("readme.txt"),
            "Пошаговая инструкция по установке мода в игру\n\nНовая машина для Сан Андреаса с хорошими текстурами и звуком.\n",
        )
        .expect("write readme");
        let config = ModConfigJson {
            id: "russian_car".to_string(),
            package: source.clone(),
            source_root: Some(source),
            ..ModConfigJson::default()
        };
        let record = local_record(&root, &config, None);
        assert!(
            record.description.as_deref().is_some_and(|text| text.starts_with("Новая машина")),
            "the description is the readme's step-by-step heading: {:?}",
            record.description
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saving_one_mods_title_never_replaces_a_display_file_it_could_not_read()
    {
        // An unreadable display file reads as no records so a damaged cache
        // never breaks loading. Importing one mod then wrote that one record
        // over every other mod's title and description.
        let root = state_root_fixture("unreadable");
        let state = root.join(".sa-mod-manager");
        fs::create_dir_all(&state).expect("create fixture");
        let path = display_meta_path(&state);
        let damaged = "{\"version\":1,\"mods\":{\"a\":{\"title\":\"Keep me\"},}}";
        fs::write(&path, damaged).expect("write fixture");

        let mut records = read_display_meta(&state);
        records.insert(
            "b".to_string(),
            ModDisplayRecord {
                title: Some("B".to_string()),
                ..Default::default()
            },
        );
        let saved = write_display_meta(&state, &records);

        assert!(saved.is_err(), "the save is refused, not written over the records");
        assert_eq!(fs::read_to_string(&path).expect("read display file"), damaged);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_large_librarys_display_file_still_loads()
    {
        // One record per mod, each description up to 4000 characters: a
        // large library outgrows the 4 MiB control-file cap, and a file past
        // it read as no records at all.
        let root = state_root_fixture("large");
        let state = root.join(".sa-mod-manager");
        let description = "d".repeat(DESCRIPTION_CHARS);
        let records: BTreeMap<String, ModDisplayRecord> = (0..SAMPLE_RECORD_COUNT)
            .map(|index| {
                (
                    format!("mod{index:04}"),
                    ModDisplayRecord {
                        title: Some(format!("Mod {index}")),
                        description: Some(description.clone()),
                        ..Default::default()
                    },
                )
            })
            .collect();
        write_display_meta(&state, &records).expect("write records");
        assert!(
            fs::metadata(display_meta_path(&state)).expect("display file").len() > MAX_CONTROL_FILE_BYTES,
            "the fixture is past the control-file cap"
        );

        assert_eq!(read_display_meta(&state).len(), SAMPLE_RECORD_COUNT);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn state_root_fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-display-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).expect("remove old fixture");
        }
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }
}
