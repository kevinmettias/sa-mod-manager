// Per-script CLEO plugin dependency analysis.
//
// A compiled CLEO script (`.cs`/`.cs4`/`.cs3`) is SCM bytecode. It references
// plugin functionality by *opcode_bytes number*, not by plugin name, so the only way
// to know which plugins a script needs is to walk its instructions and collect
// the opcodes it uses, then map each opcode_bytes to the plugin that provides it.
//
// Two data sources make this possible:
//   * the game's `CLEO/.config/sa.json` opcode_bytes database gives each opcode_bytes's
//     parameter count (needed to advance the instruction pointer correctly);
//   * CLEO5's `source/.OpcodeMap.csv` assigns opcode_bytes *ranges* to plugins.
//
// The walker is deliberately conservative: the moment it meets an opcode_bytes it
// cannot size (missing from the database) or a parameter byte it does not
// recognize, it stops and marks the disassembly incomplete rather than guessing
// — so a reported dependency is always one actually reached in clean bytecode.

use crate::prelude::*;

mod opcode_database;
mod bytecode_walk;
mod plugin_ranges;
mod elevated_capabilities;

pub(crate) use self::opcode_database::{ScriptOpcodeDatabase, load_opcode_db};
use self::bytecode_walk::should_collect_opcodes;
use self::plugin_ranges::{extension_for_opcode, plugin_file_for_extension};
use self::elevated_capabilities::capability_for_opcode;

/// Analyze one script's bytecode against the opcode_bytes database.
pub(crate) fn analyze_script(bytes: &[u8], db: &ScriptOpcodeDatabase) -> ScriptDeps
{
    let mut used = BTreeSet::new();
    let complete = should_collect_opcodes(bytes, db, &mut used);
    let mut plugins = BTreeSet::new();
    let mut unmapped = BTreeSet::new();
    let mut capabilities = BTreeSet::new();
    for opcode_bytes in used
    {
        if let Some(capability) = capability_for_opcode(opcode_bytes)
        {
            capabilities.insert(capability);
        }
        let Some(extension) = extension_for_opcode(opcode_bytes) else {
            continue;
        };
        if extension == "CLEO core"
        {
            continue;
        }
        match plugin_file_for_extension(extension)
        {
            Some(file) => {
                plugins.insert(file.to_string());
            }
            None => {
                unmapped.insert(extension.to_string());
            }
        }
    }
    return ScriptDeps {
        plugins,
        unmapped_extensions: unmapped,
        capabilities,
        complete,
    };
}

/// What a script needs: the bundled plugin files it depends on, any plugin
/// extensions with no known bundled file, the elevated capabilities it exercises,
/// and whether the walk finished cleanly.
pub(crate) struct ScriptDeps
{
    /// Required bundled plugin files, by stem (e.g. `SA.IniFiles`).
    pub(crate) plugins: BTreeSet<String>,
    /// Plugin extensions used but not mapped to a known file (e.g. `ImGUI`).
    pub(crate) unmapped_extensions: BTreeSet<String>,
    /// Elevated capabilities the script uses (memory access, DLL loading, file
    /// I/O) — a trust hint when reviewing an unknown script.
    pub(crate) capabilities: BTreeSet<&'static str>,
    /// False if disassembly stopped early; `plugins` may then be incomplete.
    pub(crate) complete: bool,
}

#[cfg(test)]
mod tests;
