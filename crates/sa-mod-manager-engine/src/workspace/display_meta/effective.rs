//! Merging the owner's overrides, the provider record and the mod's config into the display every surface renders.

use super::{Path, ModConfigJson, ModDisplayRecord, ModMeta, EffectiveDisplay, humanize_mod_name, summarize_text, SUMMARY_CHARS, DisplayThumbnail, PathBuf};

/// Merge provider metadata, the mod's own config and the owner's overrides into
/// the value every surface renders.
pub fn effective_display(
    state_root: &Path,
    config: &ModConfigJson,
    record: Option<&ModDisplayRecord>,
    meta: Option<&ModMeta>,
) -> EffectiveDisplay
{
    return merged_display(state_root, config, record, meta, true);
}

/// The part of the display that a row of a list shows: the title, what stands beside it,
/// and the thumbnail, without copying a whole description and page address that the row
/// never reads.
pub fn list_display(
    state_root: &Path,
    config: &ModConfigJson,
    record: Option<&ModDisplayRecord>,
    meta: Option<&ModMeta>,
) -> EffectiveDisplay
{
    return merged_display(state_root, config, record, meta, false);
}

fn merged_display(
    state_root: &Path,
    config: &ModConfigJson,
    record: Option<&ModDisplayRecord>,
    meta: Option<&ModMeta>,
    with_long: bool,
) -> EffectiveDisplay
{
    // The record is only read, so it is borrowed: copying it for every frame of a list
    // would copy all of its text for nothing.
    let unset = ModDisplayRecord::default();
    let record = record.unwrap_or(&unset);
    let manual_title = meta
        .and_then(|meta| meta.display_name.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let told_title = record
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    // A release page is often called after the release: several mods of one
    // author would all have the same number for a name.
    let record_title = told_title.filter(|title| return !is_only_a_version(title));
    let config_title = config
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| return !value.is_empty() && !is_only_a_version(value));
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
    let description_text = meta
        .and_then(|meta| meta.description.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            record
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        });
    let description = with_long.then(|| return description_text.map(str::to_string)).flatten();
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
            description_text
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
        // "latest" is what was asked for; the page says which one that was.
        .filter(|version| return !version.eq_ignore_ascii_case("latest"))
        .or_else(|| return told_title.filter(|title| return is_only_a_version(title)).map(str::to_string))
        .or_else(|| return record.version.clone())
        .or_else(|| config.release_version.clone());
    let page_url = if with_long
    {
        record
            .page_url
            .clone()
            .or_else(|| config.update_source.as_ref().and_then(|source| source.page_url.clone()))
    }
    else
    {
        None
    };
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
    // Whether the cached picture is there is asked where it is decoded; asking here is a
    // look at the disk for every row of a list on every frame.
    return Some(super::super::thumbnail::thumbnail_path(state_root, thumbnail));
}

/// `2.1.2` or `v1.4`: digits with dots between them, and nothing that names.
fn is_only_a_version(title: &str) -> bool
{
    let digits = title.strip_prefix(['v', 'V']).unwrap_or(title);
    return digits.contains('.') && digits.split('.').all(|part| return !part.is_empty() && part.bytes().all(|byte| return byte.is_ascii_digit()));
}
