//! What one game's package says about its priority loader: the numbers its mod
//! folders have and the profiles its config file keeps. The config itself is
//! read and written by the plugin that answers `modloader_ini` for that game.

use super::Path;
use crate::capabilities::package_store::{RuntimePriorityScale, RuntimeProfilesSpec};
use crate::game::GameContext;
use crate::model::RuntimeCapability;
use std::path::PathBuf;

/// The rules of one game's priority loader. A game without such a loader has
/// the plain scale and no profiles.
#[derive(Clone, Debug)]
pub(crate) struct LoaderRules
{
    game_root: PathBuf,
    scale: RuntimePriorityScale,
    profiles: Option<RuntimeProfilesSpec>,
}

/// The loader's profiles, for a loader that keeps some.
#[derive(Clone, Copy)]
pub(crate) struct LoaderProfiles<'rules>
{
    pub(super) rules: &'rules LoaderRules,
    pub(super) declared: &'rules RuntimeProfilesSpec,
}

impl LoaderRules
{
    pub(crate) fn of_game(game_root: &Path) -> Self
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
    pub(crate) fn scale(&self) -> RuntimePriorityScale
    {
        return self.scale;
    }

    pub(crate) fn profiles(&self) -> Option<LoaderProfiles<'_>>
    {
        return self.profiles.as_ref().map(|declared| return LoaderProfiles { rules: self, declared });
    }

    /// Ask the game's plugin about the loader's config. What the package
    /// declares goes along, so that a plugin several games share answers with
    /// this game's numbers and names where the config leaves one out.
    pub(crate) fn ask(&self, action: &str, mut payload: serde_json::Value) -> Option<serde_json::Value>
    {
        if let Some(object) = payload.as_object_mut()
        {
            object.insert(
                "loader".to_string(),
                serde_json::json!({
                    "default_priority": self.scale.default,
                    "priority_limit": self.scale.limit,
                    "default_profile": self.profiles.as_ref().map(|profiles| return profiles.default.as_str()),
                    "managed_prefix": self.profiles.as_ref().map(|profiles| return profiles.managed_prefix.as_str()),
                }),
            );
        }
        return super::invoke_modloader_ini(&self.game_root, action, payload);
    }
}
