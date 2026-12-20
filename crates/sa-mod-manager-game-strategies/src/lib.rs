//! Strategy identifiers package `game.toml` policies select. The application
//! executes these strategies; this crate owns the stable ids and policy flags.

mod conflict;
mod deployment;
mod launch;
mod load_order;

pub use self::conflict::ConflictStrategy;
pub use self::deployment::DeploymentStrategy;
pub use self::launch::LaunchStrategy;
pub use self::load_order::LoadOrderStrategy;
