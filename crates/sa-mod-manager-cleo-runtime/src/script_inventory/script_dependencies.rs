//! Per-script plugin dependencies, read by disassembling each script against the `sa.json` opcode database.

use crate::{CleoLayout, CleoRuntime, detect_cleo_runtime, plugin_stem_lower};
use sa_mod_manager_cleo_deps::{analyze_script, load_opcode_db};
use std::collections::BTreeSet;
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::{Path, PathBuf};

/// Per-script plugin dependency analysis: disassemble each CLEO script and, using
/// the game's package-declared opcode database, report which bundled plugins it
/// needs and which of those are not installed. Only meaningful on CLEO5; a
/// script whose bytecode cannot be fully walked is flagged as partial rather
/// than reported as having no further dependencies.
pub(super) fn print_cleo_script_dependencies(
    layout: Option<&CleoLayout>,
    scripts: &[PathBuf],
    plugins: &[PathBuf],
)
{
    if detect_cleo_runtime(layout) != CleoRuntime::Cleo5 || scripts.is_empty()
    {
        return;
    }
    let Some(sa_json) = layout.and_then(|layout| layout.opcode_database.as_deref()) else
    {
        inventory_println!(
            "CLEO script dependencies: skipped (package runtime does not declare an opcode_bytes database)"
        );
        return;
    };
    let Some(db) = load_opcode_db(sa_json) else
    {
        inventory_println!(
            "CLEO script dependencies: skipped (opcode_bytes database {} not found or unreadable)",
            sa_json.display()
        );
        return;
    };

    let installed: BTreeSet<String> = plugins.iter().map(|path| plugin_stem_lower(path)).collect();
    let mut reported = false;
    for script in scripts
    {
        let Ok(bytes) = fs::read(script) else
        {
            continue;
        };
        let deps = analyze_script(&bytes, &db);
        let missing: Vec<&String> = deps
            .plugins
            .iter()
            .filter(|plugin| !installed.contains(&plugin.to_ascii_lowercase()))
            .collect();
        // Only surface scripts that need something, exercise an elevated
        // capability, or that we could not fully read.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if deps.plugins.is_empty()
            && deps.unmapped_extensions.is_empty()
            && deps.capabilities.is_empty()
            && deps.complete
        {
            continue;
        }
        if !reported
        {
            inventory_println!("CLEO script dependencies (via {}):", sa_json.display());
            reported = true;
        }
        print_one_script_dependencies(script, &deps, &missing);
    }
    if !reported
    {
        inventory_println!("CLEO script dependencies: none detected");
    }
}

pub(super) fn print_one_script_dependencies(
    script: &Path,
    deps: &sa_mod_manager_cleo_deps::ScriptDeps,
    missing: &[&String],
)
{
    let name = script
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<script>");
    let mut parts = Vec::new();
    if !deps.plugins.is_empty()
    {
        parts.push(format!(
            "needs {}",
            deps.plugins.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !missing.is_empty()
    {
        let names: Vec<&str> = missing.iter().map(|plugin| plugin.as_str()).collect();
        parts.push(format!("MISSING {}", names.join(", ")));
    }
    if !deps.unmapped_extensions.is_empty()
    {
        parts.push(format!(
            "uses {} (no bundled file mapping)",
            deps.unmapped_extensions
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !deps.capabilities.is_empty()
    {
        parts.push(format!(
            "elevated: {}",
            deps.capabilities
                .iter()
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !deps.complete
    {
        parts.push("partial: undecodable bytecode, dependencies may be incomplete".to_string());
    }
    inventory_println!("  {name}: {}", parts.join("; "));
}
