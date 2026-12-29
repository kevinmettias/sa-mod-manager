//! Capability validation: package.toml must name exactly the capability files
//! present in the package directory.

use crate::prelude::*;

const CAPABILITY_FILES: [(&str, &str); 38] = [
    ("game", "game.toml"),
    ("readme", "readme.toml"),
    ("compatibility", "compatibility.toml"),
    ("compatibility-rules", "compatibility-rules.json"),
    ("hazards", "hazards.toml"),
    ("deployment", "deployment.toml"),
    ("conflicts", "conflicts.toml"),
    ("save-layout", "save-layout.toml"),
    ("save-editor", "save-editor.toml"),
    ("progress", "progress.toml"),
    ("story", "story.toml"),
    ("skills", "skills.toml"),
    ("prices", "prices.toml"),
    ("achievements", "achievements.toml"),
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
    ("strategies", "strategies.toml"),
    ("package-shapes", "shapes.toml"),
    ("content-categories", "categories.toml"),
    ("load-order", "load-order.toml"),
    ("adopt", "adopt.toml"),
    ("launch", "launch.toml"),
    ("special-k", "special-k.toml"),
    ("tool-package", "tool-package.toml"),
    ("graphics-overlays", "graphics-overlays.toml"),
    ("memory", "memory.toml"),
    ("byte-tools", "byte-tools.toml"),
];

/// Validate declared capabilities against files and return the files of any
/// package-defined (extension) capabilities: files the host does not interpret
/// but still validates and exposes to package plugins and tooling. The error
/// names every file and capability that is wrong.
pub(super) fn validate_capability_files(
    directory: &Path,
    capabilities: &[CapabilityId],
) -> Result<BTreeMap<CapabilityId, String>, String>
{
    let mut declared = BTreeSet::new();
    let mut extension_files = BTreeMap::new();
    let mut problems = Vec::new();
    for capability in capabilities
    {
        if !declared.insert(capability.as_str())
        {
            problems.push(format!("capability `{capability}` is listed twice"));
            continue;
        }
        if let Some(file) = capability_file(capability.as_str())
        {
            if !directory.join(file).is_file()
            {
                problems.push(format!("capability `{capability}` has no `{file}` file"));
            }
            continue;
        }
        let checked = resolve_extension_capability_file(directory, capability).and_then(|file| {
            validate_extension_capability_file(directory, capability, &file)?;
            return Ok(file);
        });
        match checked
        {
            Ok(file) => drop(extension_files.insert(capability.clone(), file)),
            Err(problem) => problems.push(problem),
        }
    }
    for (capability, file) in CAPABILITY_FILES
    {
        if directory.join(file).is_file() && !declared.contains(capability)
        {
            problems.push(format!(
                "`{file}` is present but capability `{capability}` is not listed"
            ));
        }
    }
    for entry in fs::read_dir(directory)
        .map_err(|err| format!("read {}: {err}", directory.display()))?
        .filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if !entry.file_type().is_ok_and(|kind| kind.is_file())
            || name == PACKAGE_MANIFEST_FILE
            || !is_capability_data_file(&name)
        {
            continue;
        }
        let known = CAPABILITY_FILES.iter().any(|(_, file)| *file == name);
        let is_declared = Path::new(&name)
            .file_stem()
            .and_then(OsStr::to_str)
            .is_some_and(|capability| return declared.contains(capability));
        if !known && !is_declared
        {
            problems.push(format!(
                "`{name}` is present but no declared capability owns it"
            ));
        }
    }
    if !problems.is_empty()
    {
        return Err(problems.join("; "));
    }
    return Ok(extension_files);
}

const PACKAGE_MANIFEST_FILE: &str = "package.toml";

fn resolve_extension_capability_file(
    directory: &Path,
    capability: &CapabilityId,
) -> Result<String, String>
{
    let tom = format!("{capability}.toml");
    let json = format!("{capability}.json");
    let tom_exists = directory.join(&tom).is_file();
    let json_exists = directory.join(&json).is_file();
    if tom_exists && json_exists
    {
        return Err(format!(
            "capability `{capability}` has both `{tom}` and `{json}`; declare one"
        ));
    }
    if tom_exists
    {
        return Ok(tom);
    }
    if json_exists
    {
        return Ok(json);
    }
    return Err(format!(
        "capability `{capability}` is not a built-in capability and has no `{tom}` or `{json}` file"
    ));
}

fn validate_extension_capability_file(
    directory: &Path,
    capability: &CapabilityId,
    file: &str,
) -> Result<(), String>
{
    let path = directory.join(file);
    let text = fs::read_to_string(&path)
        .map_err(|err| format!("read {}: {err}", path.display()))?;
    if file.ends_with(".toml")
    {
        if let Err(err) = toml::from_str::<toml::Value>(&text)
        {
            return Err(format!(
                "capability `{capability}` file `{file}` is not valid TOML: {err}"
            ));
        }
        return Ok(());
    }
    if let Err(err) = serde_json::from_str::<serde_json::Value>(&text)
    {
        return Err(format!(
            "capability `{capability}` file `{file}` is not valid JSON: {err}"
        ));
    }
    return Ok(());
}

fn is_capability_data_file(name: &str) -> bool
{
    return name.ends_with(".toml") || name.ends_with(".json");
}

pub(super) fn capability_file(capability: &str) -> Option<&'static str>
{
    return CAPABILITY_FILES
        .iter()
        .find(|(name, _)| *name == capability)
        .map(|(_, file)| *file);
}
