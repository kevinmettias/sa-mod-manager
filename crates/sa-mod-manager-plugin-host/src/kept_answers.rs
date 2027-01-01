//! Answers of modules that are kept until something changes that they were made from.
//!
//! Reading the roads or the picture of a whole city out of a game's files takes a module
//! about a second, and every look at the map would wait for it. Each question has one
//! file. Its first line says which module was asked what, the second one what the module
//! looked at (`Looks`), and the answer follows. A file that does not fit in all of that
//! is as good as none, and the next answer takes its place.

use crate::looks::Looks;
use crate::pixel_runs::{packed, unpacked};
use crate::{ModuleRun, ReadableFolder};
use sa_mod_manager_content_identity::sha256_bytes;
use sa_mod_manager_file_system::write_bytes_atomic;
use sa_mod_manager_plugin_contract::CodecOperation;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// What a file with an answer begins with. Another number when it is written otherwise.
const KIND: &str = "module answer 1 ";

/// How many letters of a digest tell the questions to one codec apart.
const ASKED_LETTERS: usize = 16;

/// Where the pixels of a picture are in the memory of its module, by the names of the
/// fields that say so.
const PIXELS: [&str; 2] = ["rgba_ptr", "rgba_len"];
/// The same of a survey.
const BYTES: [&str; 2] = ["ptr", "len"];

/// What a module answered: the JSON text, and the memory the text may point into.
pub(crate) enum Answer
{
    Run(ModuleRun),
    Kept(KeptAnswer),
}

pub(crate) struct KeptAnswer
{
    text: String,
    memory: Vec<u8>,
}

impl Answer
{
    pub(crate) fn text(&self) -> &str
    {
        return match self
        {
            Self::Run(run) => &run.text,
            Self::Kept(kept) => &kept.text,
        };
    }

    pub(crate) fn memory(&self) -> &[u8]
    {
        return match self
        {
            Self::Run(run) => run.memory(),
            Self::Kept(kept) => &kept.memory,
        };
    }
}

/// The second line of a file.
#[derive(Serialize, Deserialize)]
struct Told
{
    looks: Looks,
    text: usize,
    /// The bytes of the pictures behind the text, and whether those are written as runs.
    memory: usize,
    is_packed: bool,
}

/// Whether answers to this are worth keeping. A save is another one each time, and
/// nobody wants copies of it; the shapes of a map are kept once they are put together, and
/// of the world what was painted from it.
pub(crate) fn is_kept(operation: CodecOperation) -> bool
{
    return match operation
    {
        CodecOperation::DecryptSave | CodecOperation::EncryptSave | CodecOperation::MapDrawing => false,
        CodecOperation::World | CodecOperation::WorldShapes | CodecOperation::WorldTextures => false,
        _ => true,
    };
}

/// The file of one question.
pub(crate) struct Place
{
    file: PathBuf,
    head: String,
}

impl Place
{
    /// Where in `folder` the answer of this module to this request is. None for a module
    /// that cannot be read: asking it says why.
    pub(crate) fn of(folder: &Path, (module, contract): (&Path, &str), (codec, operation): (&str, CodecOperation), input: &str) -> Option<Self>
    {
        let module = sha256_bytes(&fs::read(module).ok()?);
        let asked = sha256_bytes(format!("{contract}\n{input}").as_bytes());
        // A digest says first how it was made, with a colon that no file name may have.
        let letters = asked.rsplit(':').next()?.get(..ASKED_LETTERS)?;
        let is_plain = |letter: char| return letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '_');
        let codec: String = codec.chars().map(|letter| return if is_plain(letter) { letter } else { '_' }).collect();
        let file = folder.join(format!("{codec}.{operation}.{letters}.answer"));
        return Some(Self { file, head: format!("{KIND}{module} {asked}\n") });
    }

    /// The file of one survey of a codec. Its module says itself when it would make another
    /// one of the same file, so a survey outlives the module that made it: looking through the
    /// archives of a game can take a minute, and putting the surveys together some seconds.
    pub(crate) fn of_survey(folder: &Path, (codec, form): (&str, &str), number: usize) -> Self
    {
        let plain: String = codec.chars().map(|letter| return if letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '_') { letter } else { '_' }).collect();
        let made = sha256_bytes(format!("{codec}\n{form}\n{number}").as_bytes());
        return Self { file: folder.join(format!("{plain}.survey-{number}.answer")), head: format!("{KIND}survey {made}\n") };
    }

    /// The answer, when it is there and the module would still give it for this folder.
    pub(crate) fn read(&self, folder: ReadableFolder<'_>) -> Option<KeptAnswer>
    {
        let bytes = fs::read(&self.file).ok()?;
        let rest = bytes.strip_prefix(self.head.as_bytes())?;
        let (told, answer) = rest.split_at_checked(rest.iter().position(|byte| return *byte == b'\n')?)?;
        let told: Told = serde_json::from_slice(told).ok()?;
        let (text, memory) = answer.strip_prefix(b"\n")?.split_at_checked(told.text)?;
        if !told.looks.still_show(&folder.opened())
        {
            return None;
        }
        let memory = if told.is_packed { unpacked(memory, told.memory)? } else { memory.to_vec() };
        let is_whole = memory.len() == told.memory;
        return is_whole.then_some(KeptAnswer { text: String::from_utf8(text.to_vec()).ok()?, memory });
    }

    /// Keep an answer in the place of an older one. When that fails, the module is asked
    /// again the next time.
    pub(crate) fn keep(&self, run: &ModuleRun)
    {
        let Some((text, memory)) = without_the_rest(&run.text, run.memory()) else
        {
            return;
        };
        let runs = packed(&memory);
        let told = Told { looks: run.looks(), text: text.len(), memory: memory.len(), is_packed: runs.is_some() };
        let Ok(told) = serde_json::to_vec(&told) else
        {
            return;
        };
        let bytes = [self.head.as_bytes(), &told, b"\n", text.as_bytes(), runs.as_deref().unwrap_or(&memory)].concat();
        if self.file.parent().map_or(Ok(()), fs::create_dir_all).is_ok()
        {
            // error: allow what is kept only saves time
            let _ = write_bytes_atomic(&self.file, &bytes);
        }
    }
}

/// The answer with the pictures it points to and nothing else of the module's memory,
/// which is many times larger. None when it points out of that memory.
fn without_the_rest(text: &str, memory: &[u8]) -> Option<(String, Vec<u8>)>
{
    if ![PIXELS, BYTES].iter().any(|[at, _]| return text.contains(&format!("\"{at}\"")))
    {
        return Some((text.to_string(), Vec::new()));
    }
    let mut answer: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut kept = Vec::new();
    move_pictures(&mut answer, memory, &mut kept)?;
    return Some((answer.to_string(), kept));
}

/// Copy every picture that is pointed to behind the ones before it, and point there.
fn move_pictures(answer: &mut serde_json::Value, memory: &[u8], kept: &mut Vec<u8>) -> Option<()>
{
    match answer
    {
        serde_json::Value::Array(parts) =>
        {
            for part in parts
            {
                move_pictures(part, memory, kept)?;
            }
        }
        serde_json::Value::Object(fields) =>
        {
            let number = |name: &str| return fields.get(name).and_then(serde_json::Value::as_u64).and_then(|number| return usize::try_from(number).ok());
            let there = [PIXELS, BYTES].into_iter().find_map(|[at, len]| return Some((at, number(at)?, number(len)?)));
            if let Some((at, start, len)) = there
            {
                let pixels = memory.get(start..start.checked_add(len)?)?;
                fields.insert(at.to_string(), kept.len().into());
                kept.extend_from_slice(pixels);
            }
            for part in fields.values_mut()
            {
                move_pictures(part, memory, kept)?;
            }
        }
        _ => {}
    }
    return Some(());
}

#[cfg(test)]
mod tests;
