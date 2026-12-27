//! Whether a package path is documentation, a package artifact or filesystem metadata rather than installable payload.

use super::{is_documentation_folder_name, is_reference_folder_name, is_system_metadata_name, is_readme_name, is_conditional_folder_name};

/// Whether a package path is documentation rather than installable payload:
/// a documentation file name, any folder segment named as an example, sample,
/// template or docs folder, or a superseded/backup tree — unless an ancestor
/// explicitly offers it as a choice (`Optionals/…/Older versions` is content).
pub(crate) fn is_documentation_path(path: &str) -> bool
{
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some((name, ancestors)) = parts.split_last() else {
        return false;
    };
    if is_non_installable_name(name)
    {
        return true;
    }
    if ancestors
        .iter()
        .any(|folder| is_documentation_folder_name(folder))
    {
        return true;
    }
    if ancestors.iter().any(|folder| is_optional_folder_name(folder))
    {
        return false;
    }
    return is_reference_folder_name(name)
        || ancestors
            .iter()
            .any(|folder| is_reference_folder_name(folder));
}

pub(super) fn is_non_installable_name(name: &str) -> bool
{
    return is_documentation_name(name)
        || is_system_metadata_name(name)
        || is_package_artifact_name(name);
}

pub(super) fn is_documentation_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    if matches!(lower.as_str(), "docs" | "documentation" | "licenses" | "license")
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    // extension-vocabulary: allow: generic documentation and link file formats recognized by the host
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "pdf" | "doc" | "docx" | "rtf" | "jpg"
            | "jpeg" | "nfo"
    );
}

/// Screenshots, debug symbols, build projects and helper scripts are artifacts
/// of the package, not game content; they have no install destination and no
/// manual placement value.
pub(super) fn is_package_artifact_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let Some((_, extension)) = lower.rsplit_once('.') else
    {
        return false;
    };
    // extension-vocabulary: allow: generic image, debug and project artifact formats recognized by the host
    return matches!(
        extension,
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "pdb"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "hxx"
            | "sln"
            | "vcxproj"
            | "vcproj"
            | "def"
            | "bat"
            | "cmd"
            | "ps1"
            | "sh"
    );
}

/// An ancestor that explicitly offers its contents as a choice: an `Optionals`
/// folder, a conditional add-on sentence, or a folder whose name says options.
pub(super) fn is_optional_folder_name(folder: &str) -> bool
{
    let lower = folder.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}
