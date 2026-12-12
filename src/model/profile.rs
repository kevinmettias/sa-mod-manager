mod command_options;
mod display;
mod json;
mod mod_activation;
mod mod_entry;

pub(crate) use command_options::CommandOptions;
pub(crate) use display::{ProfileDisplay, profile_display, profile_label};
pub(crate) use json::{Json as ProfileJson, ProfileOrderRule}; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use mod_activation::ModActivation as ProfileModActivation; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use mod_entry::{ModEntry as ProfileModEntry, RootOverride as ProfileRootOverride}; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
