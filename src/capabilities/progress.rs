//! The generic progress engine (G8): package checklist data evaluated against
//! one annotated save into per-category counts and true completion figures.

mod items;
mod marks;
mod report;
mod schema;
#[cfg(test)]
mod tests;

use crate::adapter_codecs::CodecSet;
use crate::capabilities::AnnotatedLayout;
use crate::capabilities::package_store::{PackageOutcome, load_packages, platform_package_roots};
use crate::capabilities::save_layout::{UsedPackage, parse_save_layout};
use crate::prelude::{AppError, Path, fs};

pub(crate) use self::marks::ManualMarks;
pub(crate) use self::report::{ProgressReport, evaluate_progress};
#[cfg(test)]
pub(crate) use self::schema::parse_progress;
pub(crate) use self::schema::{ProgressLayout, parse_progress_with_codecs};

/// Load the package layouts and progress data matching one save file.
pub(crate) fn load_progress_for_save(
    path: &Path,
    bytes: &[u8],
    codecs: &CodecSet,
    install_root: &Path,
) -> Result<Option<(AnnotatedLayout, ProgressLayout)>, AppError>
{
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let roots = platform_package_roots()?;
    let packages = load_packages(&roots)?;
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if let Some(resolved) = packages.resolved(&record.id)
            && let Some(spec) = &resolved.codecs
        {
            for external in &spec.codecs
            {
                codecs.declare_external(external.id.clone());
            }
        }
        let layout_path = record.directory.join("save-layout.toml");
        if !layout_path.is_file()
        {
            continue;
        }
        let layout_text = fs::read_to_string(&layout_path)
            .map_err(|err| AppError::Usage(format!("read {}: {err}", layout_path.display())))?;
        let layout = parse_save_layout(&layout_text)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let Some(save_format) = layout.match_file(&file_name, size) else
        {
            continue;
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
        let mut annotated = save_format
            .interpret_with_codecs(bytes, codecs, install_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        annotated.package = Some(UsedPackage {
            id: record.id.clone(),
            version: package.version.clone(),
            content_identity: package.content_identity.clone(),
        });
        return Ok(Some((annotated, progress)));
    }
    return Ok(None);
}
