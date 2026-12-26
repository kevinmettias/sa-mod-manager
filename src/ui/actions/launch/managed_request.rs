//! Requesting a managed save-session launch: resolving save roots, the first-use vault choice and the external-change confirmation.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    LaunchSaveSet, ManagedBackend, ManagedLaunchRequest,
    NativeLaunchSettings,
    PendingVaultChoice, SanAndreasModUi, VaultBackend,
};
use crate::workspace::recover_abandoned_sessions;
use super::{PathBuf, AppError, resolve_save_policy, SavePolicyOverrides, is_save_set_present, ManagedLaunchPlan, default_vault_name, set_profile_save_set, SaveRootSource, NewSaveSetSource, create_save_set, preflight_save_session, SessionPreflight, update_user_config};

pub(in crate::ui::actions) type UiSaveRoots = (Vec<(String, PathBuf)>, Option<String>);

/// Which managed launch a request describes.
pub(in crate::ui::actions) struct ManagedLaunchTarget
{
    pub(in crate::ui::actions) backend: ManagedBackend,
    pub(in crate::ui::actions) native: Option<NativeLaunchSettings>,
}

/// Whether a first-use vault copies the live saves or starts empty.
pub(crate) enum VaultStart
{
    InheritLive,
    Empty,
}

impl VaultStart
{
    pub(in crate::ui::actions) fn is_inheriting_live(self) -> bool
    {
        return matches!(self, VaultStart::InheritLive);
    }
}

fn no_save_folder() -> AppError
{
    return AppError::Usage(
        "the game has no save folder yet; launch it once, or set the folder in the profile's save policy"
            .to_string(),
    );
}

impl SanAndreasModUi
{

    /// The live save roots of an action that cannot work without one.
    pub(in crate::ui::actions) fn required_save_roots_for_ui(
        &self,
        profile: &str,
    ) -> Result<UiSaveRoots, AppError>
    {
        return self.resolve_save_roots_for_ui(profile)?.ok_or_else(no_save_folder);
    }

    /// The live save roots of a profile, or `None` while the game has no save
    /// folder yet. A save strategy that cannot say where the saves are is an
    /// error: a launch must not go on as if there were none.
    pub(in crate::ui::actions) fn resolve_save_roots_for_ui(
        &self,
        profile: &str,
    ) -> Result<Option<UiSaveRoots>, AppError>
    {
        let policy = resolve_save_policy(
            &self.game_root(),
            profile,
            &SavePolicyOverrides::default(),
        );
        let Some(root) = policy.save_root.folder()? else
        {
            return Ok(None);
        };
        let adapter = policy.adapter.as_ref().map(|adapter| adapter.as_str().to_string());
        return Ok(Some((vec![("saves".to_string(), root.to_path_buf())], adapter)));
    }
}

impl SanAndreasModUi
{

    /// Launch the isolated environment with a managed save session. The
    /// profile's bound set wins; otherwise the first-use default vault is
    /// created from the live saves once and bound, so environment launches are
    /// vaulted by default. Returns false for a launch on the shared live saves,
    /// and when the game has no save folder yet and there is no binding, so the
    /// caller launches unmanaged. A save strategy that cannot say where the
    /// saves are stops the launch with its error.
    /// External changes are confirmed first; cloud paths are refused in the UI
    /// (the CLI has an explicit override).
    pub(in crate::ui) fn try_request_managed_environment_launch(
        &mut self,
        ctx: &egui::Context,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed environment launch is already running".to_string();
            return true;
        }
        if self.save_panel.launch == LaunchSaveSet::Shared
        {
            self.status =
                "launching the environment with the live saves unmanaged".to_string();
            return false;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(Some(resolved)) => resolved,
            Ok(None) =>
            {
                if self.selected_profile_save_set().is_some()
                {
                    self.record_error(no_save_folder());
                    return true;
                }
                self.status = "the game has no save folder yet; launching the environment \
                               without a managed save session"
                    .to_string();
                return false;
            }
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Named(save_set) =>
            {
                if !is_save_set_present(&self.game_root(), &save_set)
                {
                    self.record_error(AppError::Usage(format!(
                        "save set `{save_set}` no longer exists"
                    )));
                    return true;
                }
                return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            LaunchSaveSet::Default | LaunchSaveSet::Shared => {}
        }
        if let Some(save_set) = self.selected_profile_save_set()
        {
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        // First use of the default vault: honor it only if it already exists;
        // otherwise ask whether to inherit the live saves once or start empty.
        let vault = default_vault_name(&profile);
        if is_save_set_present(&self.game_root(), &vault)
        {
            if let Err(err) =
                set_profile_save_set(&self.game_root(), &profile, Some(&vault))
            {
                self.record_error(err);
                return true;
            }
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set: vault,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        self.pending_vault_choice = Some(PendingVaultChoice {
            profile,
            save_set: vault,
            adapter,
            roots,
            backend: VaultBackend::Environment,
        });
        self.status = "choose how to initialize this profile's save vault".to_string();
        return true;
    }
}

impl SanAndreasModUi
{

    /// Launch the profile natively (journaled materialize + run) inside a
    /// managed save session. The Saves picker selects the set; native stays
    /// shared when no set is selected.
    pub(in crate::ui) fn try_request_native_managed_launch(
        &mut self,
        ctx: &egui::Context,
        save_set: String,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed launch is already running".to_string();
            return true;
        }
        if !is_save_set_present(&self.game_root(), &save_set)
        {
            self.record_error(AppError::Usage(format!(
                "save set `{save_set}` no longer exists"
            )));
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.required_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        let variant = self.inputs.variant.trim();
        let variant = if variant.is_empty()
        {
            None
        }
        else
        {
            Some(variant.to_string())
        };
        let native = NativeLaunchSettings {
            activate: self.profile_panel.activate,
            force: self.force_preflight,
            variant,
        };
        return self.try_queue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                backend: ManagedBackend::Native,
                native: Some(native),
            },
                    },
                );
    }
}

impl SanAndreasModUi
{

    /// Resolve a first-use vault choice and start the managed launch.
    /// `VaultStart::InheritLive` captures the current live saves as revision 1;
    /// otherwise the vault starts empty.
    pub(in crate::ui) fn resolve_vault_choice(
        &mut self,
        ctx: &egui::Context,
        start: VaultStart,
    )
    {
        let inherit_live = start.is_inheriting_live();
        let Some(choice) = self.pending_vault_choice.take() else {
            return;
        };
        let game_root = self.game_root();
        let created = {
            let sources: Vec<SaveRootSource<'_>> = choice
                .roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let source = if inherit_live
            {
                NewSaveSetSource::Live(&sources)
            }
            else
            {
                NewSaveSetSource::Empty(&sources)
            };
            create_save_set(
                &game_root,
                &choice.save_set,
                Some("Default vault for environment launches"),
                source,
            )
        };
        if let Err(err) = created
        {
            self.record_error(err);
            return;
        }
        if let Err(err) =
            set_profile_save_set(&game_root, &choice.profile, Some(&choice.save_set))
        {
            self.record_error(err);
            return;
        }
        self.status = format!(
            "created and bound save vault {} ({})",
            choice.save_set,
            if inherit_live { "inherited the live saves" } else { "started empty" }
        );
        match choice.backend
        {
            VaultBackend::Environment =>
            {
                self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile: choice.profile,
                        save_set: choice.save_set,
                        adapter: choice.adapter,
                        roots: choice.roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            VaultBackend::Vfs => self.start_vfs_launch(ctx),
        }
    }
}

impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the environment managed
    /// launch, or queue the external-change confirmation first.
    pub(in crate::ui::actions) fn try_continue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        return self.try_queue_managed_launch(
            ctx,
            ManagedLaunchPlan {
                target: ManagedLaunchTarget {
                    backend: ManagedBackend::Environment,
                    native: None,
                },
                ..plan
            },
        );
    }
}

impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the managed launch, or queue
    /// the external-change confirmation first.
    pub(in crate::ui::actions) fn try_queue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        let ManagedLaunchPlan {
            profile,
            save_set,
            adapter,
            roots,
            target,
        } = plan;
        // A session an earlier launch broke off, also one from this window, is
        // recovered first. The check below would refuse the launch over it.
        if let Err(err) = recover_abandoned_sessions(&self.game_root())
        {
            self.record_error(err);
            return true;
        }
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        let preflight = preflight_save_session(SessionPreflight {
        game_root: &self.game_root(),
        save_set: &save_set,
        revision: None,
        roots: &sources,
        profile: Some(&profile),
    });
        drop(sources);
        let preflight = match preflight
        {
            Ok(preflight) => preflight,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        if preflight.cloud_sync && !self.allow_cloud
        {
            self.status = "the save root is cloud-synced; tick \"Allow a cloud-synced save \
                           root for this launch\" or use `environment launch --allow-cloud`."
                .to_string();
            return true;
        }
        let request = ManagedLaunchRequest {
            backend: target.backend,
            native: target.native,
            profile,
            save_set,
            adapter,
            roots,
            accept_external: false,
            allow_cloud: self.allow_cloud,
            external_changes: preflight.external_changes,
            warnings: preflight.warnings,
        };
        if request.external_changes.is_empty()
        {
            self.start_managed_launch(ctx, request);
        }
        else
        {
            self.launch.pending_managed = Some(request);
        }
        return true;
    }
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn set_allow_cloud_saves(&mut self, allow: bool)
    {
        match update_user_config(serde_json::json!({"allow_cloud_saves": allow}))
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!(
                    "cloud-synced save roots are {} for managed launches",
                    if allow { "allowed" } else { "blocked" }
                );
            }
            Err(err) => self.record_error(err),
        }
    }

}
