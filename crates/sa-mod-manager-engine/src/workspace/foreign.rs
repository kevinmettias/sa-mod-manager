mod archive_scan;
mod activation;
mod installed_ini;
mod state_diff;

pub use self::activation::{ForeignActivationReport, activate_profile_from_foreign};
pub use self::archive_scan::scan_foreign_archives;
pub use self::installed_ini::read_installed_ini;
pub use self::state_diff::{ForeignStateDiff, diff_foreign_state};

#[cfg(test)]
mod tests;
