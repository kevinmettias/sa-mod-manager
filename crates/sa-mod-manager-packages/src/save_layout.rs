//! The generic save-layout engine (G3b): parses a package's `save-layout.toml`
//! and interprets one save's bytes into a single annotated layout.

pub mod annotated;
mod checksum;
mod context;
mod decode;
mod encode;
mod field_patterns;
mod interpreter;
mod packed_bits;
mod presets;
mod schema;
mod shown;
mod transfer;
mod typed_number;
mod validation;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::{CodecSet, own_words};
use crate::package_store::{PackageOutcome, PackageRecord, PackageSet};
use crate::prelude::*;
use self::schema::{FormatSchema, parse_and_validate};

pub use self::annotated::{AnnotatedLayout, UsedPackage};
pub(crate) use self::decode::put_number;
pub use self::encode::encode_field_value;
pub use self::presets::{FittedPreset, PresetChange, PresetText, UNPROVEN, WantedValue};
pub use self::transfer::Transfer;
pub use self::typed_number::plain_number;

/// Every save format one package's `save-layout.toml` declares.
#[derive(Debug)]
pub struct SaveLayout
{
    formats: Vec<SaveFormat>,
}

/// One validated save format.
#[derive(Debug)]
pub struct SaveFormat
{
    schema: FormatSchema,
}

impl SaveLayout
{
    /// The formats in declaration order.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn formats(&self) -> &[SaveFormat]
    {
        return &self.formats;
    }

    /// Whether a format accepts the file name as it is, with the byte size.
    fn knows_name(&self, file_name: &str, size: u64) -> bool
    {
        return self.formats.iter().any(|format| return format.matches(file_name, size));
    }

    /// The one format whose match rule accepts the file name and byte size, or the
    /// name that the file had before it was copied, when none accepts its own.
    /// More than one matching format is ambiguous and resolves to `None`.
    // multi-match-resolution: save format matching
    pub fn match_file(&self, file_name: &str, size: u64) -> Option<&SaveFormat>
    {
        let is_own_name = self.knows_name(file_name, size);
        let matches: Vec<&SaveFormat> = self
            .formats
            .iter()
            .filter(|format| {
                return if is_own_name { format.matches(file_name, size) } else { format.matches_copy(file_name, size) };
            })
            .collect();
        if matches.len() == 1
        {
            return matches.first().copied();
        }
        if matches.len() > 1
        {
            crate::warnings::log_warn!(
                "save file `{file_name}` matches more than one format in one save layout; refusing to choose the first"
            );
        }
        return None;
    }

    /// The size that a save of this name has, when a format knows the name but
    /// asks for another size than the file's.
    fn size_by_name(&self, file_name: &str, size: u64) -> Option<u64>
    {
        let rules = self.formats.iter().map(|format| return &format.schema.match_rule);
        let is_named = |glob: &String| return glob_matches(glob, file_name) || names_within(file_name).any(|name| return glob_matches(glob, name));
        let named = rules.filter(|rule| return rule.name_glob.as_ref().is_some_and(is_named));
        return named.filter_map(|rule| return rule.size).find(|expected| return *expected != size);
    }
}

impl SaveFormat
{
    /// The format's declared id.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn id(&self) -> &str
    {
        return &self.schema.id;
    }

    /// Whether the save commands (`inspect`, `get`, `patch`) route this
    /// format through the interpreter.
    pub fn is_routed(&self) -> bool
    {
        return self.schema.route;
    }

    /// Whether the format's match rule accepts a file name and byte size.
    pub fn matches(&self, file_name: &str, size: u64) -> bool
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

    /// Whether the rule accepts a name within the name of the file. A rule without a
    /// name has looked at everything already.
    fn matches_copy(&self, file_name: &str, size: u64) -> bool
    {
        let has_name = self.schema.match_rule.name_glob.is_some();
        return has_name && names_within(file_name).any(|name| return self.matches(name, size));
    }

    /// Interpret one save's bytes into the annotated layout.
    pub fn interpret(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        return interpreter::interpret_layout(&self.schema, bytes);
    }

    /// Decode a save body through this format's optional codec, if any.
    pub fn decode_bytes(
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
        let Some(decoded) = codecs.decrypt_save(codec, install_root, bytes).map_err(about_the_save)? else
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
    pub fn is_decoded(&self) -> bool
    {
        return self.schema.decode.is_some();
    }

    /// The save file for bytes [`Self::decode_bytes`] returned, with values
    /// changed in place. The codec rebuilds the checksums inside.
    pub fn encode_bytes(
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
        return codecs.encrypt_save(codec, install_root, &bytes).map_err(about_the_save)?.ok_or_else(|| {
            return AppError::Usage(format!("format `{}` names unknown encode codec `{codec}`", self.schema.id));
        });
    }

    /// Every preset the format declares.
    pub fn preset_texts(&self) -> Vec<PresetText>
    {
        return self.schema.preset.iter().map(|preset| return preset.text()).collect();
    }

    /// The presets that find something to set in one interpreted save.
    pub fn presets_for(&self, save: &AnnotatedLayout) -> Result<Vec<FittedPreset>, AppError>
    {
        let fitted = self.schema.preset.iter().filter_map(|preset| return preset.fit(save).transpose());
        return fitted.collect();
    }

    /// How each field of an interpreted save goes over to another save, in the
    /// order of its fields.
    pub fn transfers(&self, save: &AnnotatedLayout) -> Vec<Transfer>
    {
        return transfer::transfers(&self.schema, save);
    }

    /// Decode and interpret one save's bytes.
    pub fn interpret_with_codecs(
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
    pub fn write_checksum(&self, bytes: &mut [u8]) -> Result<u32, AppError>
    {
        return checksum::write_checksum(&self.schema, bytes);
    }
}

/// What a codec says about a save. The names of the parts it came through say nothing about it.
fn about_the_save(error: AppError) -> AppError
{
    return AppError::Usage(own_words(&error));
}

/// Parse and validate one `save-layout.toml` document.
pub fn parse_save_layout(text: &str) -> Result<SaveLayout, AppError>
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
pub fn unique_package_layout<'a>(
    packages: &'a PackageSet,
    file_name: &str,
    size: u64,
) -> Result<Option<(&'a PackageRecord, SaveLayout)>, AppError>
{
    let (layouts, unreadable) = loaded_layouts(packages);
    // The save of one game is not taken for a copy of another's.
    let is_own_name = layouts.iter().any(|(_, layout)| return layout.knows_name(file_name, size));
    let is_match = |layout: &SaveLayout| return layout.match_file(file_name, size).is_some() && (!is_own_name || layout.knows_name(file_name, size));
    let matches: Vec<(&PackageRecord, SaveLayout)> = layouts.into_iter().filter(|(_, layout)| return is_match(layout)).collect();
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

/// Why a file that is named like a save is none that can be read: the package
/// that knows the name, and the size its saves have. A save that was cut off
/// while it was written is such a file.
pub fn wrong_size_for_name(packages: &PackageSet, file_name: &str, size: u64) -> Option<(String, u64)>
{
    let (layouts, _) = loaded_layouts(packages);
    return layouts.into_iter().find_map(|(record, layout)| return Some((record.id.clone(), layout.size_by_name(file_name, size)?)));
}

/// The save layout of every loaded package that has one, and the first error of
/// one that cannot be read.
fn loaded_layouts(packages: &PackageSet) -> (Vec<(&PackageRecord, SaveLayout)>, Option<AppError>)
{
    let mut layouts: Vec<(&PackageRecord, SaveLayout)> = Vec::new();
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
                    .map_err(|err| return record.file_problem(&err));
            });
        match parsed
        {
            Ok(layout) => layouts.push((record, layout)),
            Err(err) =>
            {
                crate::warnings::log_warn!("skipping an unreadable save layout: {err}");
                unreadable.get_or_insert(err);
            }
        }
    }
    return (layouts, unreadable);
}

/// The parts of a file name that may be the name the game gave the file. People and
/// programs call a copy `SGTA50000.bak`, `slot1.sav (2)` or `before the heist slot1.sav`,
/// so each part begins and ends where something that is no letter or digit stands.
fn names_within(file_name: &str) -> impl Iterator<Item = &str>
{
    let between = |(place, letter): (usize, char)| return (!letter.is_alphanumeric()).then_some((place, place.saturating_add(letter.len_utf8())));
    let gaps: Vec<(usize, usize)> = file_name.char_indices().filter_map(between).collect();
    let begins: Vec<usize> = std::iter::once(0).chain(gaps.iter().map(|(_, behind)| return *behind)).collect();
    let ends: Vec<usize> = gaps.iter().map(|(before, _)| return *before).chain([file_name.len()]).collect();
    return begins.into_iter().flat_map(move |begin| {
        return ends.clone().into_iter().filter_map(move |end| return file_name.get(begin..end).filter(|name| return !name.is_empty()));
    });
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
