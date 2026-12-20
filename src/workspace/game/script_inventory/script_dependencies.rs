//! Per-script plugin dependencies, read by disassembling each script against the `sa.json` opcode database.

use super::super::super::cleo_deps::{analyze_script, load_opcode_db};
use super::{Path, PathBuf, detect_cleo_runtime, CleoRuntime, BTreeSet, plugin_stem_lower, fs, cleo_layout};

/// Per-script plugin dependency analysis: disassemble each CLEO script and, using
/// the game's `sa.json` opcode_bytes database, report which bundled plugins it needs and
/// which of those are not installed. Only meaningful on CLEO5 (that is where
/// `sa.json` lives); a script whose bytecode cannot be fully walked is flagged as
/// partial rather than reported as having no further dependencies.
pub(in crate::workspace::game) fn print_cleo_script_dependencies(game_root: &Path, scripts: &[PathBuf], plugins: &[PathBuf])
{
    if detect_cleo_runtime(game_root) != CleoRuntime::Cleo5 || scripts.is_empty()
    {
        return;
    }
    let Some(sa_json) = cleo_layout(game_root).and_then(|layout| layout.opcode_database) else {
        println!(
            "CLEO script dependencies: skipped (package runtime does not declare an opcode_bytes database)"
        );
        return;
    };
    let Some(db) = load_opcode_db(&sa_json) else {
        println!(
            "CLEO script dependencies: skipped (opcode_bytes database {} not found or unreadable)",
            sa_json.display()
        );
        return;
    };

    let installed: BTreeSet<String> = plugins.iter().map(|path| plugin_stem_lower(path)).collect();
    let mut reported = false;
    for script in scripts
    {
        let Ok(bytes) = fs::read(script) else {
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
            println!("CLEO script dependencies (via {}):", sa_json.display());
            reported = true;
        }
        print_one_script_dependencies(script, &deps, &missing);
    }
    if !reported
    {
        println!("CLEO script dependencies: none detected");
    }
}

pub(in crate::workspace::game) fn print_one_script_dependencies(
    script: &Path,
    deps: &super::super::super::cleo_deps::ScriptDeps,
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
    println!("  {name}: {}", parts.join("; "));
}
