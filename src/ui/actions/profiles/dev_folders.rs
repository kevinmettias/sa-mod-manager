//! Linking, refreshing and unlinking development folders into the selected profile.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{link_dev_folder, DevLinkRequest, unlink_dev_package, refresh_local_package};

impl SanAndreasModUi
{

    pub(in crate::ui) fn link_dev_folder_from_ui(&mut self)
    {
        let target = self.inputs.dev_link_target.trim().to_string();
        if target.is_empty()
        {
            self.status =
                "enter a game-relative target for the development folder".to_string();
            return;
        }
        let Some(source) = rfd::FileDialog::new()
            .set_title("Choose development folder")
            .pick_folder()
        else {
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match link_dev_folder(DevLinkRequest {
            game_root: &game_root,
            profile: &profile,
            source: &source,
            target: &target,
            id: None,
            source_subpath: None,
        })
        {
            Ok(report) =>
            {
                self.status = format!(
                    "linked {} ({} file(s)) to {}",
                    report.id, report.files, report.target
                );
                self.inputs.dev_link_target.clear();
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_unlink_dev_package(&mut self, id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Unlink development package".to_string(),
            message: format!(
                "Remove `{id}` from every profile and move its local package record and mod \
                 config to the manager trash? The developer source folder is never touched."
            ),
            confirm_label: "Unlink".to_string(),
            action: ConfirmAction::UnlinkDevPackage(id.to_string()),
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn unlink_dev_package_now(&mut self, id: &str)
    {
        match unlink_dev_package(&self.game_root(), id, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "unlinked {} from {} profile(s){}",
                    report.id,
                    report.profiles.len(),
                    if report.package_removed
                    {
                        "; package and config moved to trash"
                    }
                    else
                    {
                        ""
                    }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_dev_package_now(&mut self, id: &str)
    {
        match refresh_local_package(&self.game_root(), id)
        {
            Ok(()) =>
            {
                self.status = format!("refreshed the baseline for {id}");
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}
