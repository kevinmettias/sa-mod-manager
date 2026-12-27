//! What one game's package says about its priority loader: the numbers its mod
//! folders have and the profiles its config file keeps. The config itself is
//! read and written by the plugin that answers `loader_config` for that game.

use super::Path;
use crate::capabilities::package_store::{RuntimePriorityScale, RuntimeProfilesSpec};
use crate::game::GameContext;
use crate::model::RuntimeCapability;
use sa_mod_manager_plugin_contract::loader;
use std::path::PathBuf;

/// The rules of one game's priority loader. A game without such a loader has
/// the plain scale and no profiles.
#[derive(Clone, Debug)]
pub struct LoaderRules
{
    game_root: PathBuf,
    scale: RuntimePriorityScale,
    profiles: Option<RuntimeProfilesSpec>,
}

/// The loader's profiles, for a loader that keeps some.
#[derive(Clone, Copy)]
pub struct LoaderProfiles<'rules>
{
    pub(super) rules: &'rules LoaderRules,
    pub(super) declared: &'rules RuntimeProfilesSpec,
}

impl LoaderRules
{
    pub fn of_game(game_root: &Path) -> Self
    {
        return Self::of_context(game_root, &GameContext::resolve(game_root));
    }

    pub(crate) fn of_context(game_root: &Path, context: &GameContext) -> Self
    {
        let runtime = context
            .infrastructure_spec()
            .and_then(|spec| return spec.runtime_with(RuntimeCapability::FolderPriorities));
        return Self {
            game_root: game_root.to_path_buf(),
            scale: runtime.map(|runtime| return runtime.priorities).unwrap_or_default(),
            profiles: runtime.and_then(|runtime| return runtime.profiles.clone()),
        };
    }

    /// The numbers the package gives the loader's folders.
    pub fn scale(&self) -> RuntimePriorityScale
    {
        return self.scale;
    }

    pub fn profiles(&self) -> Option<LoaderProfiles<'_>>
    {
        return self.profiles.as_ref().map(|declared| return LoaderProfiles { rules: self, declared });
    }

    /// What the package declares, as a plugin is told it.
    pub(crate) fn declared_facts(&self) -> serde_json::Value
    {
        let profiles = self.profiles.as_ref();
        return serde_json::json!({
            loader::DEFAULT_PRIORITY: self.scale.default,
            loader::PRIORITY_LIMIT: self.scale.limit,
            loader::DEFAULT_PROFILE: profiles.map(|profiles| return profiles.default.as_str()),
            loader::MANAGED_PREFIX: profiles.map(|profiles| return profiles.managed_prefix.as_str()),
        });
    }

    /// Ask the game's plugin about the loader's config. What the package
    /// declares goes along, so that a plugin several games share answers with
    /// this game's numbers and names where the config leaves one out.
    pub fn ask(&self, action: &str, mut payload: serde_json::Value) -> Option<serde_json::Value>
    {
        if let Some(object) = payload.as_object_mut()
        {
            object.insert(loader::LOADER.to_string(), self.declared_facts());
        }
        return super::invoke_folder_loader_config(&self.game_root, action, payload);
    }
}
