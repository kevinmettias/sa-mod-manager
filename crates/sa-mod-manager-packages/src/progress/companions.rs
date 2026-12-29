//! The files a game keeps beside its saves, read for the categories whose
//! state is not in the save itself.

use crate::adapter_codecs::CodecSet;
use crate::AnnotatedLayout;
use crate::save_layout::SaveLayout;
use crate::prelude::*;
use super::schema::ProgressLayout;

/// Reads a file kept beside a save, by its name; `None` when there is none.
/// The caller decides where "beside" is: the save's folder, or the save set
/// revision the save was read from.
pub(crate) type ReadBeside<'a> = dyn Fn(&str) -> Result<Option<Vec<u8>>, AppError> + 'a;

/// Every companion file a checklist names, with its interpreted layout or the
/// reason it could not be read.
#[derive(Debug, Default)]
pub(super) struct Companions
{
    files: BTreeMap<String, Result<AnnotatedLayout, String>>,
}

/// What companion files are read with: the save's own package, and the place
/// the save came from.
pub(super) struct CompanionReader<'a>
{
    pub(super) layout: &'a SaveLayout,
    pub(super) codecs: &'a CodecSet,
    pub(super) install_root: &'a Path,
    pub(super) beside: &'a ReadBeside<'a>,
}

impl Companions
{
    /// The files that could be read, by name.
    pub(super) fn read(&self) -> impl Iterator<Item = (&str, &AnnotatedLayout)>
    {
        return self.files.iter().filter_map(|(name, file)| {
            return file.as_ref().ok().map(|layout| return (name.as_str(), layout));
        });
    }

    /// Why nothing is known from the file `name`. What that means comes first, for a place
    /// where the rest is cut off.
    pub(super) fn reason_unread(&self, name: &str) -> String
    {
        let why = match self.files.get(name)
        {
            Some(Err(reason)) => reason.clone(),
            Some(Ok(_)) | None => format!("`{name}` was not read with this save"),
        };
        return format!("not known here, as {why}");
    }
}

impl CompanionReader<'_>
{
    /// Read each companion file `progress` names, once.
    pub(super) fn read_all(&self, progress: &ProgressLayout) -> Companions
    {
        let mut companions = Companions::default();
        let names = progress.categories.iter().filter_map(|category| return category.companion.as_ref());
        for name in names
        {
            if !companions.files.contains_key(name)
            {
                companions.files.insert(name.clone(), self.read_one(name));
            }
        }
        return companions;
    }

    fn read_one(&self, name: &str) -> Result<AnnotatedLayout, String>
    {
        let bytes = (self.beside)(name)
            .map_err(|err| return format!("`{name}` cannot be read: {err}"))?
            .ok_or_else(|| return format!("there is no `{name}` beside this save"))?;
        let size = u64::try_from(bytes.len())
            .map_err(|err| return format!("`{name}` cannot be read: {err}"))?;
        let format = self.layout.match_file(name, size).ok_or_else(|| {
            return format!("the `{name}` beside this save has an unknown format ({size} bytes)");
        })?;
        return format
            .interpret_with_codecs(&bytes, self.codecs, self.install_root)
            .map_err(|err| return format!("`{name}` cannot be read: {err}"));
    }
}
