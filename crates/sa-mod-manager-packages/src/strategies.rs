//! The strategies the host offers. A package chooses one by its id, or names a
//! plugin of its own.

mod bootstrap;
mod conflict;
mod deployment;
mod launch;
mod load_order;
mod placement;
mod saves;

pub use self::bootstrap::BootstrapStrategy;
pub use self::conflict::ConflictStrategy;
pub use self::deployment::DeploymentStrategy;
pub use self::launch::LaunchStrategy;
pub use self::load_order::LoadOrderStrategy;
pub use self::placement::PlacementStrategy;
pub use self::saves::SaveStrategy;
