//! Classifies shared targets a run never copies (runtime-layer, save) and documentation-only targets.

use super::{AppError, is_runtime_layer_file, Path, is_readme_name, is_legal_document_name, is_system_metadata_name};

/// Classify a shared target an ordinary run never copies: the game executable
/// and loader proxies are runtime-layer files, and resolved save names are user
/// data. Everything else is ordinary copied content.
pub(crate) fn protected_target_kind(target: &str) -> Option<String>
{
    return protected_target_kind_for_context(None, target);
}

/// The same classification for a report. A target the game's save strategy
/// cannot judge is listed as protected with the reason: a run refuses it.
pub(crate) fn protected_target_kind_for_context(
    context: Option<&crate::game::GameContext>,
    target: &str,
) -> Option<String>
{
    return decided_target_protection(context, target)
        .unwrap_or_else(|error| return Some(format!("possibly a save: {error}")));
}

/// The same classification for a deployment, which stops when the game's save
/// strategy cannot say whether the target is a save.
pub(crate) fn decided_target_protection(
    context: Option<&crate::game::GameContext>,
    target: &str,
) -> Result<Option<String>, AppError>
{
    if is_runtime_layer_file(Path::new(target))
    {
        return Ok(Some("runtime-layer".to_string()));
    }
    let name = target.rsplit('/').next().unwrap_or(target);
    let is_save = match context
    {
        Some(context) => context.is_save_file_name(name)?,
        None => false,
    };
    return Ok(is_save.then(|| return "save".to_string()));
}

/// A shared target that carries documentation only: a readme, licence, system
/// metadata file or a documentation-format document. Generic `.txt` is not
/// enough on its own — GTA IV/V `commandline.txt` and engine data tables are
/// functional — so only documentation-looking names qualify.
pub(crate) fn is_documentation_target(target: &str) -> bool
{
    let name = target.rsplit('/').next().unwrap_or(target);
    if is_documentation_file_name(name)
    {
        return true;
    }
    let Some((_, extension)) = name.rsplit_once('.') else
    {
        return false;
    };
    // extension-vocabulary: allow: generic documentation file formats recognized by the host
    return matches!(
        extension.to_ascii_lowercase().as_str(),
        "md" | "nfo" | "pdf" | "rtf" | "doc" | "docx" | "htm" | "html" | "url" | "lnk"
    );
}

/// Documentation-looking file names: readmes, licences and system metadata.
pub(in crate::workspace::compat) fn is_documentation_file_name(name: &str) -> bool
{
    return is_readme_name(name) || is_legal_document_name(name) || is_system_metadata_name(name);
}
