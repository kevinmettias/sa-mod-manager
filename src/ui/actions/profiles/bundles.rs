//! Exporting and importing a portable profile bundle and showing what an import brought in.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{export_profile_bundle, acquire_run_lock, import_profile_bundle, BundleImportRequest, ProfileBundleImport};

impl SanAndreasModUi
{

    /// Export the selected profile plus its mod configs as a portable JSON
    /// bundle (the CLI's `profile-export`).
    pub(in crate::ui) fn export_profile_bundle_from_ui(&mut self)
    {
        let profile = self.selected_profile.clone();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export profile bundle")
            .set_file_name(format!("{profile}.samm-profile.json"))
            .add_filter("Profile bundle", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match export_profile_bundle(&game_root, &profile, Some(&path))
        {
            Ok(export) => {
                self.last_error = None;
                self.status = format!("exported {} mod(s) to {}", export.mods, export.path);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Import a portable profile bundle, refusing to overwrite an existing
    /// profile (the CLI's `profile-import` without `--force`).
    pub(in crate::ui) fn import_profile_bundle_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import profile bundle")
            .add_filter("Profile bundle", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: &path,
        name_override: None,
        force: false,
        activate: false,
    }));
        match result
        {
            Ok(import)=> self.show_bundle_import(import),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Show what a portable profile import brought in and what needs attention.
    pub(in crate::ui::actions) fn show_bundle_import(&mut self, import: ProfileBundleImport)
    {
        self.last_error = None;
        let missing = if import.missing_library.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} mod source(s) missing, re-import those packages",
                import.missing_library.len()
            )
        };
        let mismatched = if import.content_mismatches.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} source(s) differ from the bundle's recorded identity",
                import.content_mismatches.len()
            )
        };
        let launcher = import
            .dropped_launcher
            .as_ref()
            .map(|launcher| format!("; its launcher outside the game folder ({launcher}) was not imported"))
            .unwrap_or_default();
        let save_folders = if import.dropped_save_folders.is_empty()
        {
            String::new()
        }
        else
        {
            "; its save folder settings name the exporter's folders and were not imported".to_string()
        };
        self.status = format!(
            "imported profile {} ({} mod config(s), {} kept){}{}{}{}",
            import.profile,
            import.imported_mods,
            import.kept_existing,
            missing,
            mismatched,
            launcher,
            save_folders
        );
        self.selected_profile = import.profile;
        self.refresh();

    }
}
