//! Strategy identifiers package capability policies select. The application
//! executes these strategies; this crate owns the stable ids and policy flags.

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
