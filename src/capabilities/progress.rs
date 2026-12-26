//! The generic progress engine (G8): package checklist data evaluated against
//! one annotated save into per-category counts and true completion figures.

mod applies;
mod companions;
mod element_state;
mod items;
mod marks;
mod report;
mod save_fields;
mod save_states;
mod schema;
mod state;
mod state_schema;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::CodecSet;
use crate::capabilities::AnnotatedLayout;
use crate::capabilities::package_store::{PackageOutcome, platform_packages};
use crate::capabilities::save_layout::{UsedPackage, unique_package_layout};
use crate::prelude::{AppError, Path, fs};

pub(crate) use self::companions::ReadBeside;
pub(crate) use self::marks::ManualMarks;
pub(crate) use self::report::{ProgressReport, evaluate_progress};
#[cfg(test)]
pub(crate) use self::report::CategoryProgress;
#[cfg(test)]
pub(crate) use self::schema::parse_progress;
pub(crate) use self::schema::{ProgressLayout, parse_progress_with_codecs};

/// One save to check, with the place its companion files are read from.
pub(crate) struct SaveToCheck<'a>
{
    pub(crate) path: &'a Path,
    pub(crate) bytes: &'a [u8],
    pub(crate) beside: &'a ReadBeside<'a>,
}

/// One save's checklist data: the save and the files beside it as the game's
/// package describes them, and the package's checklist.
#[derive(Debug)]
pub(crate) struct SaveChecklist
{
    pub(crate) annotated: AnnotatedLayout,
    pub(crate) progress: ProgressLayout,
    companions: self::companions::Companions,
}

impl SaveChecklist
{
    /// The checklist report, with `marks` for the items the save leaves unknown.
    pub(crate) fn report(&self, marks: &ManualMarks) -> ProgressReport
    {
        return self::report::evaluate_with_companions(
            &self.progress,
            &self.annotated,
            &self.companions,
            marks,
        );
    }
}

/// Load the package layouts and progress data matching one save file, without
/// the files beside it: the items those hold stay unknown.
pub(crate) fn load_progress_for_save(
    path: &Path,
    bytes: &[u8],
    codecs: &CodecSet,
    install_root: &Path,
) -> Result<Option<(AnnotatedLayout, ProgressLayout)>, AppError>
{
    let save = SaveToCheck {
        path,
        bytes,
        beside: &|_| return Ok(None),
    };
    let checklist = load_checklist(&save, codecs, install_root)?;
    return Ok(checklist.map(|checklist| return (checklist.annotated, checklist.progress)));
}

/// Load the checklist of one save: the save and the files beside it, read with
/// the layouts and progress data of the package that knows the save.
// multi-match-resolution: package save layout routing
pub(crate) fn load_checklist(
    save: &SaveToCheck<'_>,
    codecs: &CodecSet,
    install_root: &Path,
) -> Result<Option<SaveChecklist>, AppError>
{
    let bytes = save.bytes;
    let file_name = save
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let Some((record, layout)) = unique_package_layout(&packages, &file_name, size)? else
    {
        return Ok(None);
    };
    let PackageOutcome::Loaded(package) = &record.outcome else
    {
        return Ok(None);
    };
    if let Some(resolved) = packages.resolved(&record.id)
        && let Some(spec) = &resolved.codecs
    {
        for external in &spec.codecs
        {
            codecs.declare_external(external);
        }
    }
    let Some(save_format) = layout.match_file(&file_name, size) else
    {
        return Ok(None);
    };
    let progress_path = record.directory.join("progress.toml");
    if !progress_path.is_file()
    {
        return Err(AppError::Usage(format!(
            "package `{}` has no progress.toml",
            record.id
        )));
    }
    let progress_text = fs::read_to_string(&progress_path)
        .map_err(|err| AppError::Usage(format!("read {}: {err}", progress_path.display())))?;
    let progress = parse_progress_with_codecs(&progress_text, Some(codecs), Some(install_root))
        .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
    let is_companion = progress.categories.iter().any(|category| {
        return category
            .companion
            .as_ref()
            .is_some_and(|name| return name.eq_ignore_ascii_case(&file_name));
    });
    if is_companion
    {
        return Err(AppError::Usage(format!(
            "`{file_name}` is kept beside the saves and is read with each of them; choose one of the saves"
        )));
    }
    let mut annotated = save_format
        .interpret_with_codecs(bytes, codecs, install_root)
        .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
    annotated.package = Some(UsedPackage {
        id: record.id.clone(),
        version: package.version.clone(),
        content_identity: package.content_identity.clone(),
    });
    let progress = progress.for_save(&annotated);
    let companions = self::companions::CompanionReader {
        layout: &layout,
        codecs,
        install_root,
        beside: save.beside,
    }
    .read_all(&progress);
    return Ok(Some(SaveChecklist {
        annotated,
        progress,
        companions,
    }));
}
