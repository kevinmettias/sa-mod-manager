//! Building a mod's offline display record from its package metadata, readme and bundled picture.

use super::{Path, ModConfigJson, ModDisplayRecord, document_text, repair_mojibake, first_readme_title, first_readme_paragraph, is_title_mod_id_match, humanize_mod_name, is_instruction_first, is_mojibake_shaped, summarize_text, DESCRIPTION_CHARS, SUMMARY_CHARS, unix_now};

/// Build the offline record for one mod. Hosted records keep their title,
/// description and picture unless a field is missing; a local record is free to
/// improve from package metadata or a readme.
pub(crate) fn local_record(
    state_root: &Path,
    config: &ModConfigJson,
    existing: Option<&ModDisplayRecord>,
) -> ModDisplayRecord
{
    use super::super::readme_scan;
    let source_root = config
        .source_root
        .clone()
        .filter(|path| path.is_dir())
        .or_else(|| config.package.is_dir().then(|| config.package.clone()));
    let documents = || return source_root.as_deref().map(readme_scan::readme_documents).unwrap_or_default();
    let mut record = record_from_texts(config, documents, existing);
    if record.thumbnail.is_none()
        && let Some(root) = source_root.as_deref()
        && let Some(candidate) =
            super::super::thumbnail::find_thumbnail_candidate(root, &config.package_metadata)
        && let Ok(thumbnail) =
            super::super::thumbnail::cache_thumbnail_from_file(state_root, &config.id, &candidate, "package")
    {
        record.thumbnail = Some(thumbnail);
    }
    record.fetched_unix = unix_now();
    return record;
}

/// The record without a picture: what the package declares and what its texts, with
/// their names, say. They are read only where something is missing.
pub(crate) fn record_from_texts(
    config: &ModConfigJson,
    documents: impl FnOnce() -> Vec<(String, String)>,
    existing: Option<&ModDisplayRecord>,
) -> ModDisplayRecord
{
    let hosted = existing.is_some_and(|record| {
        matches!(record.source_kind.as_str(), "nexus" | "github")
    });
    let mut record = existing.cloned().unwrap_or_default();
    if !hosted
    {
        record.source_kind = "derived".to_string();
        record.local_only = true;
    }

    let mut readme_title = None;
    let mut readme_paragraph = None;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !hosted || record.title.is_none() || record.description.is_none()
    {
        let documents = documents();
        let chosen = documents
            .iter()
            .find(|(name, _)| name.to_lowercase().contains("readme"))
            .or_else(|| documents.first());
        if let Some((name, text)) = chosen
        {
            let document_text_value = document_text(name, text);
            let text = repair_mojibake(&document_text_value);
            readme_title = first_readme_title(&text);
            readme_paragraph = first_readme_paragraph(&text, readme_title.as_deref());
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
                    && !is_instruction_first(description)
                    && !is_mojibake_shaped(description)
            })
            .map(str::to_string);
        record.description = metadata_description
            .clone()
            .or(readme_paragraph)
            .map(|description| summarize_text(&description, DESCRIPTION_CHARS))
            .filter(|description| {
                !description.is_empty()
                    && !is_instruction_first(description)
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
    return record;
}
