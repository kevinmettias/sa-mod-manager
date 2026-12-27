//! The generic save-layout engine (G3b): parses a package's `save-layout.toml`
//! and interprets one save's bytes into a single annotated layout.

pub(crate) mod annotated;
mod checksum;
mod context;
mod decode;
mod encode;
mod field_patterns;
mod interpreter;
mod presets;
mod schema;
mod shown;
mod transfer;
mod validation;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::{PackageOutcome, PackageRecord, PackageSet};
use crate::prelude::*;
use self::schema::{FormatSchema, parse_and_validate};

pub(crate) use self::annotated::{AnnotatedLayout, UsedPackage};
pub(crate) use self::encode::encode_field_value;
pub(crate) use self::presets::{FittedPreset, PresetChange, PresetText, UNPROVEN, WantedValue};
pub(crate) use self::transfer::Transfer;

/// Every save format one package's `save-layout.toml` declares.
#[derive(Debug)]
pub(crate) struct SaveLayout
{
    formats: Vec<SaveFormat>,
}

/// One validated save format.
#[derive(Debug)]
pub(crate) struct SaveFormat
{
    schema: FormatSchema,
}

impl SaveLayout
{
    /// The formats in declaration order.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn formats(&self) -> &[SaveFormat]
    {
        return &self.formats;
    }

    /// The one format whose match rule accepts the file name and byte size.
    /// More than one matching format is ambiguous and resolves to `None`.
    // multi-match-resolution: save format matching
    pub(crate) fn match_file(&self, file_name: &str, size: u64) -> Option<&SaveFormat>
    {
        let matches: Vec<&SaveFormat> = self
            .formats
            .iter()
            .filter(|format| return format.matches(file_name, size))
            .collect();
        if matches.len() == 1
        {
            return matches.first().copied();
        }
        if matches.len() > 1
        {
            crate::logging::log_warn!(
                "save file `{file_name}` matches more than one format in one save layout; refusing to choose the first"
            );
        }
        return None;
    }
}

impl SaveFormat
{
    /// The format's declared id.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn id(&self) -> &str
    {
        return &self.schema.id;
    }

    /// Whether the save commands (`inspect`, `get`, `patch`) route this
    /// format through the interpreter.
    pub(crate) fn is_routed(&self) -> bool
    {
        return self.schema.route;
    }

    /// Whether the format's match rule accepts a file name and byte size.
    pub(crate) fn matches(&self, file_name: &str, size: u64) -> bool
    {
        if let Some(pattern) = &self.schema.match_rule.name_glob
        {
            if !glob_matches(pattern, file_name)
            {
                return false;
            }
        }
        if let Some(expected) = self.schema.match_rule.size
        {
            if size != expected
            {
                return false;
            }
        }
        return true;
    }

    /// Interpret one save's bytes into the annotated layout.
    pub(crate) fn interpret(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        return interpreter::interpret_layout(&self.schema, bytes);
    }

    /// Decode a save body through this format's optional codec, if any.
    pub(crate) fn decode_bytes(
        &self,
        bytes: &[u8],
        codecs: &CodecSet,
        install_root: &Path,
    ) -> Result<Vec<u8>, AppError>
    {
        let Some(codec) = self.schema.decode.as_deref() else
        {
            return Ok(bytes.to_vec());
        };
        let Some(decoded) = codecs.decrypt_save(codec, install_root, bytes)? else
        {
            return Err(AppError::Usage(format!(
                "format `{}` names unknown decode codec `{codec}`",
                self.schema.id
            )));
        };
        return Ok(decoded);
    }

    /// Whether a codec reads the file before the layout does. It then also
    /// checks what checksums the file has, which the layout does not see.
    pub(crate) fn is_decoded(&self) -> bool
    {
        return self.schema.decode.is_some();
    }

    /// The save file for bytes [`Self::decode_bytes`] returned, with values
    /// changed in place. The codec rebuilds the checksums inside.
    pub(crate) fn encode_bytes(
        &self,
        bytes: Vec<u8>,
        codecs: &CodecSet,
        install_root: &Path,
    ) -> Result<Vec<u8>, AppError>
    {
        let Some(codec) = self.schema.encode.as_deref() else
        {
            return Ok(bytes);
        };
        return codecs.encrypt_save(codec, install_root, &bytes)?.ok_or_else(|| {
            return AppError::Usage(format!("format `{}` names unknown encode codec `{codec}`", self.schema.id));
        });
    }

    /// Every preset the format declares.
    pub(crate) fn preset_texts(&self) -> Vec<PresetText>
    {
        return self.schema.preset.iter().map(|preset| return preset.text()).collect();
    }

    /// The presets that find something to set in one interpreted save.
    pub(crate) fn presets_for(&self, save: &AnnotatedLayout) -> Result<Vec<FittedPreset>, AppError>
    {
        let fitted = self.schema.preset.iter().filter_map(|preset| return preset.fit(save).transpose());
        return fitted.collect();
    }

    /// How each field of an interpreted save goes over to another save, in the
    /// order of its fields.
    pub(crate) fn transfers(&self, save: &AnnotatedLayout) -> Vec<Transfer>
    {
        return transfer::transfers(&self.schema, save);
    }

    /// Decode and interpret one save's bytes.
    pub(crate) fn interpret_with_codecs(
        &self,
        bytes: &[u8],
        codecs: &CodecSet,
        install_root: &Path,
    ) -> Result<AnnotatedLayout, AppError>
    {
        let decoded = self.decode_bytes(bytes, codecs, install_root)?;
        return self.interpret(&decoded);
    }

    /// Recompute this format's checksum over `bytes` and store it in place.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn write_checksum(&self, bytes: &mut [u8]) -> Result<u32, AppError>
    {
        return checksum::write_checksum(&self.schema, bytes);
    }
}

/// Parse and validate one `save-layout.toml` document.
pub(crate) fn parse_save_layout(text: &str) -> Result<SaveLayout, AppError>
{
    let file = parse_and_validate(text)?;
    let formats = file
        .formats
        .into_iter()
        .map(|schema| SaveFormat { schema })
        .collect();
    return Ok(SaveLayout { formats });
}

/// The loaded package whose save layout has one unique format matching a file.
/// More than one matching package is an ambiguity error, never a first-package
/// choice. A package whose layout cannot be read does not stop another game's
/// save: its error is returned only when no package matches the file.
// multi-match-resolution: package save layout routing
pub(crate) fn unique_package_layout<'a>(
    packages: &'a PackageSet,
    file_name: &str,
    size: u64,
) -> Result<Option<(&'a PackageRecord, SaveLayout)>, AppError>
{
    let mut matches: Vec<(&PackageRecord, SaveLayout)> = Vec::new();
    let mut unreadable: Option<AppError> = None;
    for record in packages.records()
    {
        if !matches!(&record.outcome, PackageOutcome::Loaded(_))
        {
            continue;
        }
        let layout_path = record.directory.join("save-layout.toml");
        if !layout_path.is_file()
        {
            continue;
        }
        let parsed = fs::read_to_string(&layout_path)
            .map_err(|err| return AppError::Usage(format!("read {}: {err}", layout_path.display())))
            .and_then(|text| {
                return parse_save_layout(&text)
                    .map_err(|err| return AppError::Usage(format!("package `{}`: {err}", record.id)));
            });
        let layout = match parsed
        {
            Ok(layout) => layout,
            Err(err) =>
            {
                crate::logging::log_warn!("skipping an unreadable save layout: {err}");
                unreadable.get_or_insert(err);
                continue;
            }
        };
        if layout.match_file(file_name, size).is_some()
        {
            matches.push((record, layout));
        }
    }
    if matches.len() > 1
    {
        let ids: Vec<&str> = matches.iter().map(|(record, _)| return record.id.as_str()).collect();
        return Err(AppError::Usage(format!(
            "save file `{file_name}` matches more than one package layout ({}); it is ambiguous, so name the game it belongs to (`--game <game folder>` on the saves commands)",
            ids.join(", ")
        )));
    }
    return match (matches.into_iter().next(), unreadable)
    {
        (None, Some(err)) => Err(err),
        (found, _) => Ok(found),
    };
}

fn glob_matches(pattern: &str, name: &str) -> bool
{
    let pattern_chars: Vec<char> = pattern.to_lowercase().chars().collect();
    let name_chars: Vec<char> = name.to_lowercase().chars().collect();
    return glob_match_chars(&pattern_chars, &name_chars);
}

fn glob_match_chars(pattern: &[char], text: &[char]) -> bool
{
    let Some((head, rest)) = pattern.split_first() else
    {
        return text.is_empty();
    };
    if *head == '*'
    {
        if glob_match_chars(rest, text)
        {
            return true;
        }
        return match text.split_first()
        {
            Some((_, tail)) => glob_match_chars(pattern, tail),
            None => false,
        };
    }
    let Some((letter, tail)) = text.split_first() else
    {
        return false;
    };
    if *head == '?' || *head == *letter
    {
        return glob_match_chars(rest, tail);
    }
    return false;
}
