//! The generic save-layout engine (G3b): parses a package's `save-layout.toml`
//! and interprets one save's bytes into a single annotated layout.

pub(crate) mod annotated;
mod checksum;
mod context;
mod decode;
mod interpreter;
mod schema;
mod validation;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::CodecSet;
use crate::prelude::*;
use self::schema::{FormatSchema, parse_and_validate};

pub(crate) use self::annotated::{AnnotatedLayout, UsedPackage};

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

    /// The first format whose match rule accepts the file name and byte size.
    pub(crate) fn match_file(&self, file_name: &str, size: u64) -> Option<&SaveFormat>
    {
        return self
            .formats
            .iter()
            .find(|format| format.matches(file_name, size));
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
