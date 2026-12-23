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
    let mut matched: Option<(&RuntimeStepSpec, usize)> = None;
    for runtime in steps
    {
        for name in &runtime.names
        {
            if !object.contains(name.as_str())
            {
                continue;
            }
            let length = name.len();
            match matched
            {
                None =>
                {
                    matched = Some((runtime, length));
                }
                Some((existing, existing_length)) if length > existing_length =>
                {
                    matched = Some((runtime, length));
                }
                Some((existing, existing_length))
                    if length == existing_length && !std::ptr::eq(existing, runtime) =>
                {
                    return None;
                }
                Some(_) =>
                {}
            }
        }
    }
    let runtime = matched?.0;
    let shipped = entries.iter().any(|entry| {
        let name = file_name(&entry.path);
        return !entry.is_dir && runtime.files.iter().any(|file| return name.eq_ignore_ascii_case(file));
    });
    if shipped
    {
        return None;
    }
    return Some(runtime.label.clone());
}
