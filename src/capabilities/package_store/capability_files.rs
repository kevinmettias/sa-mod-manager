//! Capability validation: package.toml must name exactly the capability files
//! present in the package directory.

use crate::prelude::*;

const CAPABILITY_FILES: [(&str, &str); 3] = [
    ("save-layout", "save-layout.toml"),
    ("progress", "progress.toml"),
    ("world-map", "world-map.toml"),
];

pub(super) fn validate_capability_files(
    directory: &Path,
    capabilities: &[String],
) -> Result<(), String>
{
    let mut declared = BTreeSet::new();
    for capability in capabilities
    {
        if !declared.insert(capability.as_str())
        {
            return Err(format!("capability `{capability}` is listed twice"));
        }
        let Some(file) = capability_file(capability) else
        {
            return Err(format!("unknown capability `{capability}`"));
        };
        if !directory.join(file).is_file()
        {
            return Err(format!("capability `{capability}` has no `{file}` file"));
        }
    }
    for (capability, file) in CAPABILITY_FILES
    {
        if directory.join(file).is_file() && !declared.contains(capability)
        {
            return Err(format!(
                "`{file}` is present but capability `{capability}` is not listed"
            ));
        }
    }
    return Ok(());
}

fn capability_file(capability: &str) -> Option<&'static str>
{
    return CAPABILITY_FILES
        .iter()
        .find(|(name, _)| *name == capability)
        .map(|(_, file)| *file);
}
