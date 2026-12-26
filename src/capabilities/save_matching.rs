//! Asking a game's save rules about a file name, with the strategy resolved.
//!
//! A `SaveSpec` is data and answers nothing by itself: its strategy may be the
//! declared name rules or the plugin of the package it was resolved for. Every
//! question goes through `SaveMatcher`, which takes that plugin first, so no
//! caller can take a custom strategy for "this game has no such file".

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::plugin_operations::PluginOperation;
use crate::game::SaveStrategy;
use crate::model::StrategyId;
use crate::prelude::*;

/// A save policy whose strategy is resolved.
#[derive(Clone, Debug)]
pub(crate) enum SaveMatcher<'a>
{
    /// The package's declared name rules decide.
    Rules(SaveNameRules<'a>),
    /// A package plugin decides.
    Plugin(SaveStrategyPlugin),
}

/// A file name the save strategy recognised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SaveName
{
    pub(crate) slot: Option<u32>,
}

/// The package plugin that executes one save strategy.
#[derive(Clone, Debug)]
pub(crate) struct SaveStrategyPlugin
{
    plugin: ExternalPluginSpec,
    strategy_id: StrategyId,
}

/// The name rules of a rule-scan save policy. Only `SaveMatcher` makes one, so
/// a policy that delegates to a plugin never answers from its rules.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SaveNameRules<'a>
{
    spec: &'a SaveSpec,
}

impl<'a> SaveMatcher<'a>
{
    /// The rules or the plugin that answer for `spec`. A custom strategy whose
    /// package has no plugin for it is an error: without the plugin nothing can
    /// be said about a file.
    pub(crate) fn resolve(spec: &'a SaveSpec) -> Result<Self, AppError>
    {
        let strategy_text = match &spec.strategy
        {
            Some(SaveStrategy::RuleScan) => return Ok(Self::Rules(SaveNameRules { spec })),
            Some(SaveStrategy::Custom(strategy_text)) => strategy_text,
            None =>
            {
                return Err(AppError::Usage(
                    "the save rules of this game name no save strategy".to_string(),
                ));
            }
        };
        let strategy_id = StrategyId::parse(strategy_text).map_err(|reason| {
            return AppError::Usage(format!("saves strategy `{strategy_text}`: {reason}"));
        })?;
        let plugin = spec.strategy_plugin.clone().ok_or_else(|| {
            return AppError::Usage(format!(
                "saves strategy `{strategy_id}` has no plugin declared for the saves concern"
            ));
        })?;
        return Ok(Self::Plugin(SaveStrategyPlugin::new(plugin, strategy_id)));
    }

    /// Whether `name` is a save file of this game, and its slot. `game_root` is
    /// the folder a plugin may read while it decides.
    pub(crate) fn recognise(
        &self,
        game_root: &Path,
        name: &str,
    ) -> Result<Option<SaveName>, AppError>
    {
        return match self
        {
            Self::Rules(rules) => Ok(rules.recognise(name)),
            Self::Plugin(plugin) => plugin.recognise(game_root, name),
        };
    }

    /// Whether `name` is a save file of this game.
    pub(crate) fn matches_file_name(&self, game_root: &Path, name: &str) -> Result<bool, AppError>
    {
        return Ok(self.recognise(game_root, name)?.is_some());
    }
}

impl SaveStrategyPlugin
{
    pub(crate) fn new(plugin: ExternalPluginSpec, strategy_id: StrategyId) -> Self
    {
        return Self { plugin, strategy_id };
    }

    /// Run one `resolve_saves` action with `sandbox_root` as the folder the
    /// plugin may read. `payload` gains the strategy id and the action.
    pub(crate) fn invoke(
        &self,
        sandbox_root: &Path,
        action: &str,
        mut payload: serde_json::Map<String, serde_json::Value>,
    ) -> Result<serde_json::Value, AppError>
    {
        if !self.plugin.declares_operation(PluginOperation::ResolveSaves)
        {
            return Err(AppError::Usage(format!(
                "saves strategy `{}` plugin `{}` does not declare `resolve_saves`",
                self.strategy_id, self.plugin.id
            )));
        }
        payload.insert("strategy".to_string(), self.strategy_id.as_str().into());
        payload.insert("action".to_string(), action.into());
        return CodecSet::invoke_plugin(
            &self.plugin,
            sandbox_root,
            PluginOperation::ResolveSaves.id(),
            &serde_json::Value::Object(payload),
        );
    }

    /// A refusal of this plugin's answer.
    pub(crate) fn invalid_answer(&self, reason: &str) -> AppError
    {
        return AppError::Usage(format!(
            "plugin `{}` save strategy `{}`: {reason}",
            self.plugin.id, self.strategy_id
        ));
    }

    /// Read an answer's optional slot number.
    pub(crate) fn slot(&self, value: Option<&serde_json::Value>) -> Result<Option<u32>, AppError>
    {
        let Some(value) = value.filter(|value| return !value.is_null()) else
        {
            return Ok(None);
        };
        let Some(slot) = value.as_u64() else
        {
            return Err(self.invalid_answer("`slot` must be an unsigned integer"));
        };
        return u32::try_from(slot)
            .map(Some)
            .map_err(|_| return self.invalid_answer("`slot` is out of range"));
    }

    fn recognise(&self, game_root: &Path, name: &str) -> Result<Option<SaveName>, AppError>
    {
        let mut payload = serde_json::Map::new();
        payload.insert("name".to_string(), name.into());
        let response = self.invoke(game_root, "matches_name", payload)?;
        let Some(matches) = response.get("matches").and_then(serde_json::Value::as_bool) else
        {
            return Err(self.invalid_answer("response must have a boolean `matches`"));
        };
        let slot = self.slot(response.get("slot"))?;
        return Ok(matches.then_some(SaveName { slot }));
    }
}

impl SaveNameRules<'_>
{
    /// Whether `name` is a save file, and the slot its digits carry.
    pub(crate) fn recognise(&self, name: &str) -> Option<SaveName>
    {
        let lower = name.to_ascii_lowercase();
        let digits = self.slot_digits(&lower);
        let is_save = digits.is_some()
            || self.spec.suffixes.iter().any(|suffix| return lower.ends_with(suffix));
        return is_save.then(|| SaveName {
            slot: digits.and_then(|digits| return digits.parse::<u32>().ok()),
        });
    }

    /// Whether a snapshot keeps `name` for a declared extra file or pattern.
    pub(crate) fn is_snapshot_extra(&self, name: &str) -> bool
    {
        return is_listed(name, &self.spec.snapshot_extra_files)
            || matches_pattern(name, &self.spec.snapshot_extra_patterns);
    }

    /// Whether the rules keep `name` out of every snapshot.
    pub(crate) fn is_snapshot_excluded(&self, name: &str) -> bool
    {
        return is_listed(name, &self.spec.snapshot_exclude_files)
            || matches_pattern(name, &self.spec.snapshot_exclude_patterns);
    }

    /// The digits a lowercased name has where the digit rules expect the slot.
    fn slot_digits<'name>(&self, lower: &'name str) -> Option<&'name str>
    {
        let all_digits = |rest: &&str| {
            return !rest.is_empty() && rest.chars().all(|character| character.is_ascii_digit());
        };
        let after_prefix = self
            .spec
            .digit_prefixes
            .iter()
            .filter_map(|prefix| return lower.strip_prefix(prefix.as_str()));
        let between = self.spec.digit_prefix_suffixes.iter().filter_map(|(prefix, suffix)| {
            return lower.strip_prefix(prefix.as_str())?.strip_suffix(suffix.as_str());
        });
        return after_prefix.chain(between).find(all_digits);
    }
}

fn is_listed(name: &str, files: &[String]) -> bool
{
    return files.iter().any(|known| return known.eq_ignore_ascii_case(name));
}

/// Whether `name` matches one of the patterns, each with at most one `*`.
fn matches_pattern(name: &str, patterns: &[String]) -> bool
{
    let lower = name.to_ascii_lowercase();
    return patterns.iter().any(|pattern| {
        return match pattern.split_once('*')
        {
            Some((prefix, suffix)) =>
            {
                lower.len() >= prefix.len().saturating_add(suffix.len())
                    && lower.starts_with(prefix)
                    && lower.ends_with(suffix)
            }
            None => lower == *pattern,
        };
    });
}

#[cfg(test)]
mod tests;
