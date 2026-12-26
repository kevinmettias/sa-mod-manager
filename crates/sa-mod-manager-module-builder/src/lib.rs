//! Which crate each package's plugin module is built from, where the built
//! module is installed, and whether an installed module is still the one its
//! source makes.
//!
//! A package `packages/<id>` that answers in code has a crate
//! `crates/package-modules/<id>`. Its `plugins.toml` and `codecs.toml` name the
//! module files; each of them is a copy of that crate's one build.

mod installed;
mod modules;
mod source_digest;

pub use installed::{InstalledModule, read_installed, write_installed};
pub use modules::{MODULE_CRATES, PackageModule, module_digest, package_modules};
pub use source_digest::source_digest;
