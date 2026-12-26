//! Deployment strategy execution: copy, hardlink, and package-contributed
//! plugin strategies, including the archive edits a plugin may ask for.

use super::{Path, AppError, fs};
use super::{staged_copy::replace_destination, content_hash::file_hash};
use crate::capabilities::package_store::{ExternalPluginSpec, PluginsSpec};
use crate::prelude::*;

/// What the host should do with one source file during deployment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeployAction
{
    Copy,
    Link,
    Skip,
    ArchiveReplace(ArchiveReplacement),
}

/// An archive entry that a mod file replaces instead of being placed itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ArchiveReplacement
{
    /// The archive, relative to the game folder. It is looked up when the edit
    /// is applied: a mod deployed before this one may bring the archive.
    pub(crate) archive: PathBuf,
    pub(crate) entry: String,
    /// The mod file that becomes the entry.
    pub(crate) payload: PathBuf,
}

/// Resolved deployment strategy and, for a package-contributed strategy, the
/// plugin that decides each file's action.
///
/// There is no default: each constructor says whose files are deployed, so a
/// path that ignores the package's strategy is visible by name.
#[derive(Clone, Debug)]
pub(crate) struct DeploymentExecution
{
    strategy: crate::game::DeploymentStrategy,
    plugin: Option<ExternalPluginSpec>,
    custom_id: Option<StrategyId>,
    /// The game's plugins, for the archives a custom strategy edits. Resolved
    /// here because copy workers run on threads of their own.
    game_plugins: PluginsSpec,
    /// Whether a deployed file may be a link to the file it comes from.
    may_link: bool,
}

impl DeploymentExecution
{
    /// The strategy the package of the game at `game_root` selects for its mod
    /// files: copying when it selects none.
    pub(crate) fn for_game(game_root: &Path) -> Result<Self, AppError>
    {
        let context = crate::game::GameContext::resolve(game_root);
        context.ensure_unambiguous()?;
        let strategy = context
            .deployment_strategy()
            .unwrap_or(crate::game::DeploymentStrategy::Copy);
        return Self::in_context(&context, strategy);
    }

    /// As [`Self::for_game`], for files that stay in the game folder until
    /// they are uninstalled. An overlay leaves the game folder untouched, so a
    /// game that asks for one has no permanent files.
    pub(crate) fn for_permanent_files(game_root: &Path) -> Result<Self, AppError>
    {
        let execution = Self::for_game(game_root)?;
        if execution.strategy == crate::game::DeploymentStrategy::Overlay
        {
            return Err(AppError::Usage(
                "this game's package deploys mods through the VFS overlay, which never changes the game folder; a permanent change to it is refused. Run the profile through the overlay instead"
                    .to_string(),
            ));
        }
        return Ok(execution);
    }

    /// Plain copying whatever the package selects, for files the manager
    /// writes itself during a run: the run's loader settings, patched configs
    /// and merged files. No mod file stands behind them. A strategy has
    /// nothing to link to, and a plugin asked about them would get a source
    /// that no mod has and could drop an edit the user made to the profile.
    pub(crate) fn for_generated_files() -> Self
    {
        return Self {
            strategy: crate::game::DeploymentStrategy::Copy,
            plugin: None,
            custom_id: None,
            game_plugins: PluginsSpec::default(),
            may_link: false,
        };
    }

    /// Copy where the strategy would link, for files that come from a folder
    /// of the user's own: a link would let an edit there change the installed
    /// file, and an edit of the installed file change theirs.
    pub(crate) fn without_links(self) -> Self
    {
        return Self { may_link: false, ..self };
    }

    /// Test-only constructor pairing a strategy id with a fixture plugin.
    #[cfg(test)]
    pub(crate) fn for_test(
        strategy: crate::game::DeploymentStrategy,
        plugin: Option<ExternalPluginSpec>,
    ) -> Self
    {
        let custom_id = match &strategy
        {
            crate::game::DeploymentStrategy::Custom(text) => StrategyId::parse(text).ok(),
            _ => None,
        };
        return Self { strategy, plugin, custom_id, game_plugins: PluginsSpec::default(), may_link: true };
    }

    /// As built, with the plugins that read this fixture's archives.
    #[cfg(test)]
    pub(crate) fn with_game_plugins(self, game_plugins: PluginsSpec) -> Self
    {
        return Self { game_plugins, ..self };
    }

    /// Resolve a deployment strategy for one run. A custom strategy must name
    /// a plugin the loaded package declares for the deployment concern.
    pub(crate) fn for_strategy(
        game_root: &Path,
        strategy: crate::game::DeploymentStrategy,
    ) -> Result<Self, AppError>
    {
        return Self::in_context(&crate::game::GameContext::resolve(game_root), strategy);
    }

    fn in_context(
        context: &crate::game::GameContext,
        strategy: crate::game::DeploymentStrategy,
    ) -> Result<Self, AppError>
    {
        let game_plugins = context.plugins_spec().cloned().unwrap_or_default();
        if let crate::game::DeploymentStrategy::Custom(strategy_text) = &strategy
        {
            let strategy_id = StrategyId::parse(strategy_text).map_err(|reason| {
                AppError::Usage(format!(
                    "deployment strategy `{strategy_text}`: {reason}"
                ))
            })?;
            let plugin = context
                .strategy_plugin(StrategyConcern::Deployment, &strategy_id)
                .cloned()
                .ok_or_else(|| {
                    AppError::Usage(format!(
                        "deployment strategy `{strategy_id}` has no plugin declared for the deployment concern"
                    ))
                })?;
            return Ok(Self {
                strategy,
                plugin: Some(plugin),
                custom_id: Some(strategy_id),
                game_plugins,
                may_link: true,
            });
        }
        return Ok(Self {
            strategy,
            plugin: None,
            custom_id: None,
            game_plugins,
            may_link: true,
        });
    }

    pub(crate) fn strategy(&self) -> &crate::game::DeploymentStrategy
    {
        return &self.strategy;
    }

    /// Text that changes when this strategy could deploy the same mod files
    /// differently, for a deployment that outlives the run that made it. Plain
    /// copying has none.
    pub(crate) fn identity(&self) -> Option<String>
    {
        if self.strategy == crate::game::DeploymentStrategy::Copy
        {
            return None;
        }
        let mut parts = vec![self.strategy.id().to_string()];
        if let Some(plugin) = &self.plugin
        {
            parts.push(plugin_identity(plugin));
            parts.extend(self.game_plugins.archive_formats.iter().map(|format| {
                let reader = self
                    .game_plugins
                    .plugins
                    .iter()
                    .find(|plugin| return plugin.id == format.plugin)
                    .map_or_else(String::new, plugin_identity);
                return format!("{}={reader}", format.extensions.join(","));
            }));
        }
        return Some(parts.join("; "));
    }

    /// The plugins of the game this deploys to, which read its archives.
    pub(crate) fn game_plugins(&self) -> &PluginsSpec
    {
        return &self.game_plugins;
    }

    /// Decide how one file is deployed. A strategy that links gets its link
    /// only for a large file no game writes to: the link is the library's own
    /// file, so a game that rewrites its settings in place would change them
    /// for every profile and lose the mod's original.
    pub(crate) fn resolve_action(
        &self,
        game_root: &Path,
        source_root: &Path,
        relative_source: &Path,
        relative_dest: &Path,
        mod_id: &str,
    ) -> Result<DeployAction, AppError>
    {
        let action = self.chosen_action(game_root, source_root, relative_source, relative_dest, mod_id)?;
        if action != DeployAction::Link
        {
            return Ok(action);
        }
        let bytes = fs::metadata(source_root.join(relative_source)).map_or(0, |metadata| return metadata.len());
        let is_safe = self.may_link && crate::workspace::should_link(relative_dest, bytes);
        return Ok(if is_safe { DeployAction::Link } else { DeployAction::Copy });
    }

    /// Whether the strategy keeps a mod file out of the game. Only a package's
    /// own strategy does that.
    pub(crate) fn leaves_out(
        &self,
        game_root: &Path,
        source_root: &Path,
        relative_source: &Path,
        relative_dest: &Path,
        mod_id: &str,
    ) -> Result<bool, AppError>
    {
        if self.plugin.is_none()
        {
            return Ok(false);
        }
        let action = self.chosen_action(game_root, source_root, relative_source, relative_dest, mod_id)?;
        return Ok(action == DeployAction::Skip);
    }

    /// What the strategy itself asks for. Built-in strategies map directly; a
    /// custom strategy asks its plugin for `resolve_deployment` and validates
    /// the returned action and paths on the host side.
    fn chosen_action(
        &self,
        game_root: &Path,
        source_root: &Path,
        relative_source: &Path,
        relative_dest: &Path,
        mod_id: &str,
    ) -> Result<DeployAction, AppError>
    {
        return match &self.strategy
        {
            crate::game::DeploymentStrategy::Copy => Ok(DeployAction::Copy),
            crate::game::DeploymentStrategy::Link => Ok(DeployAction::Link),
            crate::game::DeploymentStrategy::Overlay =>
            {
                Err(AppError::Usage(
                    "overlay deployment is carried out by the VFS overlay engine, which places no files itself"
                        .to_string(),
                ))
            }
            crate::game::DeploymentStrategy::Custom(strategy_text) =>
            {
                let strategy_id = self.custom_id.as_ref().ok_or_else(|| {
                    AppError::Usage(format!(
                        "deployment strategy `{strategy_text}` has no validated id"
                    ))
                })?;
                let plugin = self.plugin.as_ref().ok_or_else(|| {
                    AppError::Usage(format!(
                        "deployment strategy `{strategy_id}` has no plugin"
                    ))
                })?;
                let source_text = relative_source.to_string_lossy().replace('\\', "/");
                let target_text = relative_dest.to_string_lossy().replace('\\', "/");
                let payload = serde_json::json!({
                    "strategy": strategy_id.as_str(),
                    "mod_id": mod_id,
                    "source": source_text,
                    "target": target_text,
                });
                let response = crate::adapter_codecs::CodecSet::invoke_plugin(
                    plugin,
                    game_root,
                    crate::capabilities::PluginOperation::ResolveDeployment.id(),
                    &payload,
                )?;
                return self.action_from_response(
                    game_root,
                    source_root,
                    &source_text,
                    &response,
                    plugin,
                    strategy_id,
                );
            }
        };
    }

    fn action_from_response(
        &self,
        game_root: &Path,
        source_root: &Path,
        source_text: &str,
        response: &serde_json::Value,
        plugin: &ExternalPluginSpec,
        strategy_id: &StrategyId,
    ) -> Result<DeployAction, AppError>
    {
        let Some(action) = response.get("action").and_then(serde_json::Value::as_str) else
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` returned no deployment action for strategy `{strategy_id}`",
                plugin.id
            )));
        };
        // dispatch-table: allow: plugin deployment action protocol
        return match action
        {
            "copy" => Ok(DeployAction::Copy),
            "link" => Ok(DeployAction::Link),
            "skip" => Ok(DeployAction::Skip),
            "archive-replace" =>
            {
                let refuse = |what: &str, reason: String| {
                    return AppError::Usage(format!("plugin `{}` {what}: {reason}", plugin.id));
                };
                let archive_text = required_plugin_text(response, "archive", plugin, strategy_id)?;
                let entry = required_plugin_text(response, "entry", plugin, strategy_id)?;
                let payload_text = match response.get("payload")
                {
                    None | Some(serde_json::Value::Null) => source_text.to_string(),
                    Some(_) => required_plugin_text(response, "payload", plugin, strategy_id)?,
                };
                let archive_relative = crate::parsing::path_from_package_root(&archive_text)
                    .map_err(|reason| return refuse("archive action path", reason.to_string()))?;
                if archive_relative.as_os_str().is_empty()
                {
                    return Err(refuse(
                        "archive action path",
                        format!("`{archive_text}` must be a game-relative file"),
                    ));
                }
                if let Some(kind) = super::protected_file_kind(
                    &archive_relative,
                    &game_root.join(&archive_relative),
                    game_root,
                )?
                {
                    return Err(refuse(
                        "archive action path",
                        format!("`{archive_text}` is a {} file, which no mod may change", kind.label()),
                    ));
                }
                validate_archive_entry_name(&entry)
                    .map_err(|reason| return refuse("archive entry", reason))?;
                let payload_relative = crate::parsing::path_from_package_root(&payload_text)
                    .map_err(|reason| return refuse("archive payload", reason.to_string()))?;
                let payload_path = source_root.join(&payload_relative);
                if !payload_path.is_file()
                {
                    return Err(AppError::Usage(format!(
                        "archive deployment payload `{payload_text}` is not a file in the mod source"
                    )));
                }
                Ok(DeployAction::ArchiveReplace(ArchiveReplacement {
                    archive: archive_relative,
                    entry,
                    payload: payload_path,
                }))
            }
            other =>
            {
                Err(AppError::Usage(format!(
                    "plugin `{}` returned unknown deployment action `{other}` for strategy `{strategy_id}`",
                    plugin.id
                )))
            }
        };
    }
}

/// A plugin by its id, contract and module bytes: an updated module may answer
/// differently.
fn plugin_identity(plugin: &ExternalPluginSpec) -> String
{
    let content = crate::workspace::sha256_file(&plugin.module_path)
        .unwrap_or_else(|_| return "unreadable".to_string());
    return format!("{}|{}|{content}", plugin.id, plugin.contract);
}

fn required_plugin_text(
    response: &serde_json::Value,
    field: &str,
    plugin: &ExternalPluginSpec,
    strategy_id: &StrategyId,
) -> Result<String, AppError>
{
    let Some(text) = response.get(field).and_then(serde_json::Value::as_str) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` archive action for strategy `{strategy_id}` is missing `{field}`",
            plugin.id
        )));
    };
    if text.trim().is_empty()
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` archive action for strategy `{strategy_id}` has an empty `{field}`",
            plugin.id
        )));
    }
    return Ok(text.trim().to_string());
}

/// The longest entry name a plugin may ask for. Formats with folders inside
/// the archive name an entry by its whole path.
const MAX_ENTRY_NAME_BYTES: usize = 1024;

/// An entry name is a file name, or a path below the archive's root with `/`
/// between its folders. Whether the format can store it is the archive
/// plugin's to say.
fn validate_archive_entry_name(entry: &str) -> Result<(), String>
{
    if entry.len() > MAX_ENTRY_NAME_BYTES
    {
        return Err(format!("`{entry}` is longer than an archive entry name"));
    }
    let is_plain = entry
        .chars()
        .all(|character| return character.is_ascii() && !character.is_control() && !matches!(character, '\\' | ':'));
    if !is_plain || entry.split('/').any(|part| return matches!(part, "" | "." | ".."))
    {
        return Err(format!("`{entry}` must be a plain ASCII name or a path inside the archive"));
    }
    return Ok(());
}

/// A copy of a mod file that may instead be hardlinked. Falls back to a copy
/// when the filesystem does not support hardlinks.
pub(super) fn copy_or_link_and_hash(
    source: &Path,
    dest: &Path,
    link: bool,
) -> Result<String, AppError>
{
    if !link
    {
        return super::staged_copy::copy_and_hash(source, dest);
    }
    let temp = super::staged_copy::temporary_sibling(dest);
    if temp.exists()
    {
        fs::remove_file(&temp).map_err(|err| {
            AppError::Tool(format!("remove stale staged file {}: {err}", temp.display()))
        })?;
    }
    if fs::hard_link(source, &temp).is_ok()
    {
        match replace_destination(&temp, dest)
        {
            Ok(()) => return file_hash(dest),
            Err(err) =>
            {
                if let Err(cleanup) = fs::remove_file(&temp)
                {
                    log_debug!(
                        "could not remove unrenamed hardlink temp {}: {cleanup}",
                        temp.display()
                    );
                }
                return Err(AppError::from(err)
                    .context(format!("replace {} with staged hardlink", dest.display())));
            }
        }
    }
    // Cross-volume or filesystem without hardlink support: the journaled copy
    // still deploys the file, with the same backup, hash and rollback record.
    return super::staged_copy::copy_and_hash(source, dest);
}
