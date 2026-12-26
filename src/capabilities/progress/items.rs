//! Building progress items from count formats or codec item sources.

use crate::adapter_codecs::CodecSet;
use crate::prelude::*;
use super::schema::{ItemsSchema, ProgressItem};

pub(super) fn build_items(
    category_id: &str,
    items: &ItemsSchema,
    codecs: Option<&CodecSet>,
    install_root: Option<&Path>,
) -> Result<Vec<ProgressItem>, AppError>
{
    if let Some(from) = &items.from
    {
        let input = CodecItemInput {
            category_id,
            from,
            codecs,
            install_root,
        };
        return validate_items(category_id, build_codec_items(items, &input)?);
    }
    let Some(count) = items.count else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` items need `count` or `from = \"codec\"`",
            category_id
        )));
    };
    if count == 0
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` items count must be positive",
            category_id
        )));
    }
    let id_format = items.id_format.as_deref().unwrap_or("");
    let name_format = items.name_format.as_deref().unwrap_or(id_format);
    let mut items = Vec::with_capacity(count);
    for index in 0..count
    {
        let id = format_item(id_format, index).map_err(|reason| {
            AppError::Usage(format!(
                "progress.toml category `{}` id_format: {reason}",
                category_id
            ))
        })?;
        let name = format_item(name_format, index).map_err(|reason| {
            AppError::Usage(format!(
                "progress.toml category `{}` name_format: {reason}",
                category_id
            ))
        })?;
        items.push(ProgressItem { id, name });
    }
    return validate_items(category_id, items);
}

// multi-match-resolution: progress item id uniqueness
pub(super) fn validate_items(
    category_id: &str,
    items: Vec<ProgressItem>,
) -> Result<Vec<ProgressItem>, AppError>
{
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for item in &items
    {
        let duplicate = !seen.insert(item.id.as_str());
        if duplicate
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{category_id}` declares duplicate item id `{}`",
                item.id
            )));
        }
    }
    return Ok(items);
}

struct CodecItemInput<'a>
{
    category_id: &'a str,
    from: &'a str,
    codecs: Option<&'a CodecSet>,
    install_root: Option<&'a Path>,
}

fn build_codec_items(
    items: &ItemsSchema,
    input: &CodecItemInput<'_>,
) -> Result<Vec<ProgressItem>, AppError>
{
    let category_id = input.category_id;
    let from = input.from;
    let codecs = input.codecs;
    let install_root = input.install_root;
    if from != "codec"
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` items `from` must be `codec`",
            category_id
        )));
    }
    if items.count.is_some() || items.id_format.is_some()
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` codec items take no `count` or `id_format`",
            category_id
        )));
    }
    let Some(codec_id) = items.codec.as_deref() else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` codec items need `codec`",
            category_id
        )));
    };
    let Some(file) = items.file.as_deref() else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` codec items need `file`",
            category_id
        )));
    };
    let Some(prefix) = items.prefix.as_deref() else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` codec items need `prefix`",
            category_id
        )));
    };
    let Some(codecs) = codecs else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` needs a codec set for `{codec_id}`",
            category_id
        )));
    };
    let Some(root) = install_root else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` needs a game install root for `{codec_id}`",
            category_id
        )));
    };
    let Some(names) = codecs.item_names(codec_id, root, file, prefix)? else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` names unknown item codec `{codec_id}`",
            category_id
        )));
    };
    if names.is_empty()
    {
        return Err(AppError::Usage(format!(
            "codec `{codec_id}` found no items in effective file `{file}`"
        )));
    }
    return Ok(names
        .into_iter()
        .map(|(id, name)| ProgressItem { id, name })
        .collect());
}

pub(super) fn format_item(pattern: &str, index: usize) -> Result<String, String>
{
    let Some((prefix, rest)) = pattern.split_once('{') else
    {
        return Err(format!("`{pattern}` has no {{...}} placeholder"));
    };
    let Some((spec, suffix)) = rest.split_once('}') else
    {
        return Err(format!("`{pattern}` has an unclosed placeholder"));
    };
    let rendered = format_placeholder(spec, index)?;
    return Ok(format!("{prefix}{rendered}{suffix}"));
}

fn format_placeholder(spec: &str, index: usize) -> Result<String, String>
{
    if spec.is_empty()
    {
        return Ok(index.to_string());
    }
    // For names: people count from 1.
    if spec == "n"
    {
        return Ok(index.saturating_add(1).to_string());
    }
    let Some(rest) = spec.strip_prefix(':') else
    {
        return Err(format!("unsupported placeholder `{{{spec}}}`"));
    };
    let zero_padded = rest.starts_with('0');
    let width_text = rest.strip_prefix('0').unwrap_or(rest);
    if width_text.is_empty() || !width_text.chars().all(|character| character.is_ascii_digit())
    {
        return Err(format!("unsupported placeholder `{{{spec}}}`"));
    }
    let width = width_text
        .parse::<usize>()
        .map_err(|err| format!("placeholder width `{width_text}`: {err}"))?;
    if zero_padded
    {
        return Ok(format!("{index:0width$}"));
    }
    return Ok(format!("{index:width$}"));
}

