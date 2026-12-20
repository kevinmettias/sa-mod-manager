//! Runtimes a readme tells the user to install into the game folder first.

use super::{PackageEntry, line_payload, file_name};
use crate::capabilities::package_store::RuntimeStepSpec;

/// The runtime a step into the game folder installs, when the step names one
/// as its object ("install Ultimate ASI Loader | into your game folder") and
/// the package does not ship it: a prerequisite, not a copy of the package.
pub(in crate::planning::analysis) fn runtime_step_requirement(
    line: &str,
    target: Option<&str>,
    entries: &[PackageEntry],
    steps: &[RuntimeStepSpec],
) -> Option<String>
{
    if target != Some(".")
    {
        return None;
    }
    let object = line_payload(line);
    let runtime = steps
        .iter()
        .find(|runtime| runtime.names.iter().any(|name| object.contains(name)))?;
    let shipped = entries.iter().any(|entry| {
        let name = file_name(&entry.path);
        return !entry.is_dir && runtime.files.iter().any(|file| name.eq_ignore_ascii_case(file));
    });
    if shipped
    {
        return None;
    }
    return Some(runtime.label.clone());
}
