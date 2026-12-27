//! Smoke tests for the strategies a package selects: every deployment path
//! follows the same entry order and the same winners, refuses a bad answer
//! before writing anything, and notices when a strategy changes.

mod harness;

#[path = "smoke_strategies/strategy_game.rs"]
mod strategy_game;
#[path = "smoke_strategies/entry_order.rs"]
mod entry_order;
#[path = "smoke_strategies/conflict_winners.rs"]
mod conflict_winners;
#[path = "smoke_strategies/environment_staleness.rs"]
mod environment_staleness;
#[path = "smoke_strategies/loader_priorities.rs"]
mod loader_priorities;
#[path = "smoke_strategies/mount_answers.rs"]
mod mount_answers;
#[path = "smoke_strategies/content_routes.rs"]
mod content_routes;
