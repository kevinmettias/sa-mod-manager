//! Deployment strategy execution: copy, hardlink, and package-contributed
//! plugin strategies, including archive-modification actions the host applies
//! through the journal.

use super::{Path, AppError, SharedJournal, fs};
use super::{journal_destination_state, sync_shared_journal, write_copy_line};
use super::{staged_copy::replace_destination, content_hash::file_hash};
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::prelude::*;

/// What the host should do with one source file during deployment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeployAction
{
    Copy,
    Link,
    Skip,
    ArchiveReplace
    {
        archive: PathBuf,
        entry: String,
        payload: PathBuf,
    },
}

/// Resolved deployment strategy and, for a package-contributed strategy, the
/// plugin that decides each file's action.
#[derive(Clone, Debug)]
pub(crate) struct DeploymentExecution
{
    strategy: crate::game::DeploymentStrategy,
    plugin: Option<ExternalPluginSpec>,
    custom_id: Option<StrategyId>,
}

impl Default for DeploymentExecution
{
    fn default() -> Self
    {
        return Self {
            strategy: crate::game::DeploymentStrategy::Copy,
            plugin: None,
            custom_id: None,
        };
    }
}

impl DeploymentExecution
{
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
        return Self { strategy, plugin, custom_id };
    }

    /// Resolve a deployment strategy for one run. A custom strategy must name
    /// a plugin the loaded package declares for the deployment concern.
    pub(crate) fn for_strategy(
        game_root: &Path,
        strategy: crate::game::DeploymentStrategy,
    ) -> Result<Self, AppError>
    {
        if let crate::game::DeploymentStrategy::Custom(strategy_text) = &strategy
        {
            let strategy_id = StrategyId::parse(strategy_text).map_err(|reason| {
                AppError::Usage(format!(
                    "deployment strategy `{strategy_text}`: {reason}"
                ))
            })?;
            let context = crate::game::GameContext::resolve(game_root);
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
            });
        }
        return Ok(Self {
            strategy,
            plugin: None,
            custom_id: None,
        });
    }

    pub(crate) fn strategy(&self) -> &crate::game::DeploymentStrategy
    {
        return &self.strategy;
    }

    /// Decide how one file is deployed. Built-in strategies map directly;
    /// a custom strategy asks its plugin for `resolve_deployment` and
    /// validates the returned action and paths on the host side.
    pub(crate) fn resolve_action(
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
                    "overlay deployment is executed by the VFS overlay engine, not a journaled run"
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
                let archive_text = required_plugin_text(response, "archive", plugin, strategy_id)?;
                let entry = required_plugin_text(response, "entry", plugin, strategy_id)?;
                let payload_text = response
                    .get("payload")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(source_text);
                let archive_relative = crate::parsing::path_from_package_root(&archive_text)
                    .map_err(|reason| {
                        AppError::Usage(format!(
                            "plugin `{}` archive action path `{archive_text}`: {reason}",
                            plugin.id
                        ))
                    })?;
                if archive_relative.as_os_str().is_empty()
                    || archive_relative.components().any(|component| {
                        matches!(component, std::path::Component::Prefix(_) | std::path::Component::RootDir)
                    })
                {
                    return Err(AppError::Usage(format!(
                        "plugin `{}` archive action path `{archive_text}` must be a game-relative file",
                        plugin.id
                    )));
                }
                validate_archive_entry_name(&entry).map_err(|reason| {
                    AppError::Usage(format!("plugin `{}` archive entry: {reason}", plugin.id))
                })?;
                let payload_relative = crate::parsing::path_from_package_root(&payload_text)
                    .map_err(|reason| {
                        AppError::Usage(format!(
                            "plugin `{}` archive payload `{payload_text}`: {reason}",
                            plugin.id
                        ))
                    })?;
                let archive = game_root.join(&archive_relative);
                if !archive.is_file()
                {
                    return Err(AppError::Usage(format!(
                        "archive deployment target `{archive_text}` is not a file under the game root"
                    )));
                }
                let payload_path = source_root.join(&payload_relative);
                if !payload_path.is_file()
                {
                    return Err(AppError::Usage(format!(
                        "archive deployment payload `{payload_text}` is not a file in the mod source"
                    )));
                }
                Ok(DeployAction::ArchiveReplace {
                    archive,
                    entry,
                    payload: payload_path,
                })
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

fn validate_archive_entry_name(entry: &str) -> Result<(), String>
{
    if entry.len() > 255
    {
        return Err(format!("`{entry}` is longer than an archive entry name"));
    }
    if !entry.is_ascii()
        || entry.chars().any(|character| {
            character.is_control() || matches!(character, '/' | '\\' | ':')
        })
    {
        return Err(format!(
            "`{entry}` must be a plain ASCII archive entry name without path separators"
        ));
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

/// Apply an archive-modification deployment action: back up the archive
/// through the journal, derive the modified archive to a temporary output,
/// replace the archive atomically, and record the copy for rollback.
pub(super) fn apply_archive_replacement(
    archive: &Path,
    entry: &str,
    payload: &Path,
    game_root: &Path,
    backup_root: &Path,
    journal: &SharedJournal,
) -> Result<(), AppError>
{
    journal_destination_state(archive, game_root, backup_root, journal)?;
    sync_shared_journal(journal)?;
    let staged = staged_archive_output(archive)?;
    let result = crate::workspace::replace_img_entry(archive, entry, payload, &staged);
    if let Err(err) = result
    {
        if staged.exists()
            && let Err(cleanup) = fs::remove_file(&staged)
        {
            log_debug!("could not remove failed archive output {}: {cleanup}", staged.display());
        }
        return Err(err);
    }
    if let Err(err) = replace_destination(&staged, archive)
    {
        if let Err(cleanup) = fs::remove_file(&staged)
        {
            log_debug!("could not remove unrenamed archive output {}: {cleanup}", staged.display());
        }
        return Err(AppError::from(err)
            .context(format!("replace {} with updated archive", archive.display())));
    }
    let hash = file_hash(archive)?;
    write_copy_line(journal, payload, archive, &hash)?;
    return Ok(());
}

fn staged_archive_output(archive: &Path) -> Result<PathBuf, AppError>
{
    let name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            AppError::Usage(format!(
                "archive deployment path {} has no file name",
                archive.display()
            ))
        })?;
    let base = unix_now();
    for attempt in 0..100u32
    {
        let candidate = archive.with_file_name(format!(
            ".{name}.sa-strategy-{}-{base}-{attempt}.tmp",
            std::process::id()
        ));
        if !candidate.exists()
        {
            return Ok(candidate);
        }
    }
    return Err(AppError::Tool(format!(
        "could not allocate a staged path beside {}",
        archive.display()
    )));
}

