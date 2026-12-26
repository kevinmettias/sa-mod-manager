//! The script archives of the game and its two episodes, and their scripts
//! read as a whole.

use crate::archive_cipher::ArchiveCipher;
use crate::image_archive::ImageArchive;
use crate::script::{Action, Operand, ScriptEvent, ScriptEvents};
use crate::{CodecError, FileSource};

use super::script_places::{Point, first_blip};
use super::{cipher, effective_path};

/// GTA IV itself and the episodes that come with it. Each has its own scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition
{
    Base,
    LostAndDamned,
    BalladOfGayTony,
}

impl Edition
{
    fn script_archive(self) -> &'static str
    {
        return match self
        {
            Self::Base => "common/data/cdimages/script.img",
            Self::LostAndDamned => "TLAD/common/data/cdimages/script.img",
            Self::BalladOfGayTony => "TBoGT/common/data/cdimages/script.img",
        };
    }
}

/// The archive an edition's positions are read from, relative to the install
/// root.
pub fn position_source<S: FileSource>(source: &S, edition: Edition) -> Result<String, CodecError>
{
    let archive = edition.script_archive();
    return effective_path(source, archive)?
        .ok_or_else(|| CodecError::new(format!("`{archive}` is missing")));
}

/// The compiled scripts of one edition.
pub struct Scripts<'a, S>
{
    source: &'a S,
    path: String,
    archive: ImageArchive,
    cipher: ArchiveCipher,
}

impl<'a, S: FileSource> Scripts<'a, S>
{
    pub fn open(source: &'a S, edition: Edition) -> Result<Self, CodecError>
    {
        return Self::open_with(source, edition, cipher(source)?);
    }

    pub(super) fn open_with(
        source: &'a S,
        edition: Edition,
        cipher: ArchiveCipher,
    ) -> Result<Self, CodecError>
    {
        let path = position_source(source, edition)?;
        let archive = ImageArchive::open(source, &path, || Ok(&cipher))?;
        return Ok(Self { source, path, archive, cipher });
    }

    /// What a script does, read as far as the caller goes on asking.
    pub(super) fn events(
        &self,
        name: &str,
    ) -> Result<impl Iterator<Item = Result<ScriptEvent, CodecError>>, CodecError>
    {
        let bytes = self.archive.read_entry(self.source, &self.path, name)?;
        let context = format!("read `{name}` in `{}`", self.path);
        let events =
            ScriptEvents::new(&bytes, &self.cipher).map_err(|err| err.within(&context))?;
        return Ok(events.map(move |event| return event.map_err(|err| err.within(&context))));
    }

    /// The first place a script marks on the map. A script that is not there or
    /// cannot be read marks none; the other items still have their places.
    pub(super) fn first_blip(&self, name: &str) -> Option<Point>
    {
        return first_blip(self.events(name).ok()?).ok().flatten();
    }

    /// A whole script.
    pub(super) fn script(&self, name: &str) -> Result<Script, CodecError>
    {
        return Ok(Script { events: self.events(name)?.collect::<Result<_, _>>()? });
    }
}

/// Everything one script does, in address order.
pub(super) struct Script
{
    pub(super) events: Vec<ScriptEvent>,
}

impl Script
{
    /// The calls of one of the game's functions: the event with its arguments.
    pub(super) fn native_calls(
        &self,
        wanted: u32,
    ) -> impl Iterator<Item = (&ScriptEvent, &[Operand])>
    {
        return self.events.iter().filter_map(move |event| match &event.action
        {
            Action::Native { hash, arguments } if *hash == wanted =>
            {
                Some((event, arguments.as_slice()))
            }
            _ => None,
        });
    }
}
