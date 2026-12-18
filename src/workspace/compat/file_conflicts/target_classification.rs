//! Classifies shared targets a run never copies (runtime-layer, save) and documentation-only targets.

use super::{GameAdapterId, is_runtime_layer_file, Path, is_readme_name, is_legal_document_name, is_system_metadata_name};

/// Classify a shared target an ordinary run never copies: the game executable
/// and loader proxies are runtime-layer files, and adapter save names are user
/// data. Everything else is ordinary copied content. Callers that already know
/// the adapter (the UI) pass it once rather than rediscovering per target.
pub(crate) fn protected_target_kind(
    adapter: Option<GameAdapterId>,
    target: &str,
) -> Option<String>
{
    return protected_target_kind_for_context(None, adapter, target);
}

pub(crate) fn protected_target_kind_for_context(
    context: Option<&crate::game::GameContext>,
    adapter: Option<GameAdapterId>,
    target: &str,
) -> Option<String>
{
    if is_runtime_layer_file(Path::new(target))
    {
        return Some("runtime-layer".to_string());
    }
    let name = target.rsplit('/').next().unwrap_or(target);
    let is_save = match context
    {
        Some(context) => context.is_save_file_name(adapter, name),
        None => adapter.is_some_and(|adapter| adapter.is_save_file_name(name)),
    };
    if is_save
    {
        return Some("save".to_string());
    }
    return None;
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
