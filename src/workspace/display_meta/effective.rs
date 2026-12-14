//! Merging the owner's overrides, the provider record and the mod's config into the display every surface renders.

use super::{Path, ModConfigJson, ModDisplayRecord, ModMeta, EffectiveDisplay, humanize_mod_name, summarize_text, SUMMARY_CHARS, DisplayThumbnail, PathBuf};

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

pub(super) fn non_empty_source(source: &str) -> String
{
    return if source.trim().is_empty() {
        "provider".to_string()
    } else {
        source.to_string()
    };
}

pub(super) fn resolve_thumbnail_path(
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
    let path = super::super::thumbnail::thumbnail_path(state_root, thumbnail);
    return path.is_file().then_some(path);
}
