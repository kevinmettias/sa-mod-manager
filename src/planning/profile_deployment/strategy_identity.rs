//! Which strategies decide a game's deployments, as text that changes when an answer could.

use crate::capabilities::package_store::ExternalPluginSpec;
use crate::game::{ConflictStrategy, GameContext, LoadOrderStrategy};
use crate::model::{StrategyConcern, StrategyId};
use crate::prelude::Path;
use crate::workspace::sha256_file;

/// The load-order and conflict strategies a game selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StrategyIdentity
{
    /// Both strategy ids, each package strategy with its plugin's id, contract
    /// and module content.
    pub(crate) text: String,
    /// Whether the host executes both strategies itself, as it did for every
    /// deployment recorded before strategies were part of a revision.
    pub(crate) is_built_in: bool,
}

/// The strategies that decide deployments for the game at `game_root`.
pub(crate) fn deployment_strategy_identity(game_root: &Path) -> StrategyIdentity
{
    let context = GameContext::resolve(game_root);
    let order = context.load_order_strategy();
    let conflicts = context.conflict_strategy();
    let is_order_built_in = !matches!(order, LoadOrderStrategy::Custom(_));
    let is_conflict_built_in = !matches!(conflicts, ConflictStrategy::Custom(_));
    let order_line = strategy_line(&context, StrategyConcern::LoadOrder, order.id(), is_order_built_in);
    let conflict_line = strategy_line(&context, StrategyConcern::Conflicts, conflicts.id(), is_conflict_built_in);
    return StrategyIdentity {
        text: format!("load-order={order_line}\nconflicts={conflict_line}"),
        is_built_in: is_order_built_in && is_conflict_built_in,
    };
}

fn strategy_line(context: &GameContext, concern: StrategyConcern, id: &str, is_built_in: bool) -> String
{
    if is_built_in
    {
        return id.to_string();
    }
    let plugin = StrategyId::parse(id)
        .ok()
        .and_then(|strategy_id| return context.strategy_plugin(concern, &strategy_id));
    return match plugin
    {
        Some(plugin) => format!("{id}|{}", plugin_line(plugin)),
        None => format!("{id}|no plugin"),
    };
}

/// A plugin by id, contract, declared module and the module's content: an
/// updated module can give another answer for the same profile.
fn plugin_line(plugin: &ExternalPluginSpec) -> String
{
    let content = sha256_file(&plugin.module_path).unwrap_or_else(|_| return "unreadable".to_string());
    return format!("{}|{}|{}|{content}", plugin.id, plugin.contract, plugin.module);
}
