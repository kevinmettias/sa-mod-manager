//! Capability validation: package.toml must name exactly the capability files
//! present in the package directory.

use crate::prelude::*;

const CAPABILITY_FILES: [(&str, &str); 25] = [
    ("game", "game.toml"),
    ("readme", "readme.toml"),
    ("compatibility", "compatibility.toml"),
    ("compatibility-rules", "compatibility-rules.json"),
    ("hazards", "hazards.toml"),
    ("deployment", "deployment.toml"),
    ("conflicts", "conflicts.toml"),
    ("save-layout", "save-layout.toml"),
    ("progress", "progress.toml"),
    ("world-map", "world-map.toml"),
    ("discovery", "discovery.toml"),
    ("placement", "placement.toml"),
    ("saves", "saves.toml"),
    ("components", "components.toml"),
    ("context-rules", "context-rules.toml"),
    ("dependencies", "dependencies.toml"),
    ("infrastructure", "infrastructure.toml"),
    ("variants", "variants.toml"),
    ("bootstrap", "bootstrap.toml"),
    ("diagnostics", "diagnostics.toml"),
    ("codecs", "codecs.toml"),
    ("plugins", "plugins.toml"),
    ("load-order", "load-order.toml"),
    ("adopt", "adopt.toml"),
    ("launch", "launch.toml"),
];

pub(super) fn validate_capability_files(
    directory: &Path,
    capabilities: &[CapabilityId],
) -> Result<(), String>
{
    let mut declared = BTreeSet::new();
    for capability in capabilities
    {
        if !declared.insert(capability.as_str())
        {
            return Err(format!("capability `{capability}` is listed twice"));
        }
        let Some(file) = capability_file(capability.as_str()) else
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
