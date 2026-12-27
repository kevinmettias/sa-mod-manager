//! Launching the selected profile through the optional VFS provider and showing its drift.

use eframe::egui;
use super::super::super::window::{
    LaunchSaveSet,
    PendingVaultChoice, ManagerWindow, VaultBackend,
};
use super::{VfsLaunchReport, vfs_provider_status, AppError, is_save_set_present, default_vault_name, ForceMode, launch_profile_via_vfs, VfsLaunchOptions};

impl ManagerWindow
{

    /// Show the finished VFS launch and any drift.
    pub(in crate::actions) fn show_vfs_launch(&mut self, report: &VfsLaunchReport)
    {
        let mut status = format!(
            "VFS launch exited (pid {}, exit {}) with {} directory mount(s)",
            report.pid, report.exit_code, report.directory_mounts
        );
        if !report.write_isolation_supported
        {
            status.push_str(
                "; write isolation is not supported, so existing-file writes are \
                 not protected",
            );
        }
        if !report.drift.is_empty()
        {
            status.push_str(&format!(
                "; {} library source(s) drifted",
                report.drift.len()
            ));
        }
        self.status = status.clone();
        self.last_error = if report.drift.is_empty()
        {
            None
        }
        else
        {
            Some(format!("VFS drift detected: {}", report.drift.join("; ")))
        };
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}

impl ManagerWindow
{

    /// Launch the selected profile through the optional VFS provider in a
    /// worker thread; the provider blocks until the game exits.
    pub(crate) fn start_vfs_launch(&mut self, ctx: &egui::Context)
    {
        if self.launch.vfs.is_some()
        {
            self.status = "a VFS launch is already running".to_string();
            return;
        }
        let provider = vfs_provider_status();
        if !provider.available
        {
            self.record_error(AppError::Usage(
                provider
                    .reason
                    .unwrap_or_else(|| "the VFS provider is not available".to_string()),
            ));
            return;
        }
        if !provider.mount_supported || !provider.launch_supported
        {
            self.record_error(AppError::Usage(
                "the VFS provider does not report mount and launch capabilities".to_string(),
            ));
            return;
        }
        if !provider.write_isolation_supported && !self.vfs_accept_writes
        {
            self.record_error(AppError::Usage(
                "the VFS provider cannot isolate writes to existing files; acknowledge the \
                 write warning before launching, or use an environment for write isolation"
                    .to_string(),
            ));
            return;
        }
        // First use of the default vault: ask before creating it, matching the
        // environment launch path. A bound set or an existing vault proceeds.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if self.save_panel.launch == LaunchSaveSet::Default
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && self.selected_profile_save_set().is_none()
            && !is_save_set_present(
                &self.game_root(),
                &default_vault_name(&self.selected_profile),
            )
        {
            match self.resolve_save_roots_for_ui(&self.selected_profile)
            {
                Ok(Some((roots, adapter))) =>
                {
                    self.pending_vault_choice = Some(PendingVaultChoice {
                        profile: self.selected_profile.clone(),
                        save_set: default_vault_name(&self.selected_profile),
                        adapter,
                        roots,
                        backend: VaultBackend::Vfs,
                    });
                    self.status =
                        "choose how to initialize this profile's save vault".to_string();
                    return;
                }
                // The launch below finds no folder either and stays unmanaged.
                Ok(None) =>
                {}
                Err(err) =>
                {
                    self.record_error(err);
                    return;
                }
            }
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let launch_profile = profile.clone();
        let (manage_saves, vfs_save_set) = match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Default => (true, None),
            LaunchSaveSet::Shared => (false, None),
            LaunchSaveSet::Named(name) => (true, Some(name)),
        };
        let allow_cloud = self.allow_cloud;
        let force = ForceMode::from_force(self.force_preflight);
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = launch_profile_via_vfs(
                &game_root,
                &launch_profile,
                VfsLaunchOptions {
                    accept_live: false,
                    allow_cloud,
                    verify: true,
                    allow_existing_writes: true,
                    manage_saves,
                    save_set: vfs_save_set,
                    force,
                },
            );
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.use_launch_choice();
        self.launch.vfs = Some(receiver);
        self.status = format!("launching {profile} through the VFS provider…");
    }
}

impl ManagerWindow
{

    pub(crate) fn poll_vfs_launch(&mut self)
    {
        let Some(receiver) = self.launch.vfs.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_vfs_launch(&report),
            Ok(Err(err)) =>
            {
                self.give_launch_choice_back();
                self.record_error(err);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.vfs = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the VFS launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}
