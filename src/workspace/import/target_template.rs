//! The default game-relative folder each target kind installs into.

use super::TargetKind;

pub(crate) fn target_template(kind: &TargetKind, package_id: &str) -> String
{
    if kind == &TargetKind::MODLOADER
    {
        return format!(
            "modloader/{}",
            crate::settings::modloader_folder_name(package_id)
        );
    }
    if kind == &TargetKind::CLEO
    {
        return "CLEO".to_string();
    }
    if kind == &TargetKind::CLEO_TEXT
    {
        return "CLEO/cleo_text".to_string();
    }
    if kind == &TargetKind::CLEO_PLUGIN
    {
        return "CLEO/cleo_plugins".to_string();
    }
    if kind == &TargetKind::CLEO_MODULES
    {
        return "CLEO/cleo_modules".to_string();
    }
    if kind == &TargetKind::CLEO_SAVES
    {
        return "CLEO/cleo_saves".to_string();
    }
    if kind == &TargetKind::SCRIPTS
    {
        return "scripts".to_string();
    }
    return ".".to_string();
}
