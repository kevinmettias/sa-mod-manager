//! The CLEO5 plugin opcode ranges, the extension owning an opcode, and the bundled `.cleo` file for each extension.

pub(super) const PLUGIN_RANGE_COUNT: usize = 11;

pub(super) const CLEO_CORE_FIRST_OPCODE: u16 = 0x2000;

pub(super) const INPUT_FIRST_OPCODE: u16 = 0x2080;

pub(super) const DEBUGGER_FIRST_OPCODE: u16 = 0x2100;

pub(super) const IMGUI_FIRST_OPCODE: u16 = 0x2200;

pub(super) const FILE_OPERATIONS_FIRST_OPCODE: u16 = 0x2300;

pub(super) const MEMORY_OPERATIONS_FIRST_OPCODE: u16 = 0x2400;

pub(super) const AUDIO_FIRST_OPCODE: u16 = 0x2500;

pub(super) const TEXT_FIRST_OPCODE: u16 = 0x2600;

pub(super) const MATH_FIRST_OPCODE: u16 = 0x2700;

pub(super) const INI_FILES_FIRST_OPCODE: u16 = 0x2800;

pub(super) const SPHERE_FIRST_OPCODE: u16 = 0x2880;

/// One CLEO5 plugin opcode_bytes range. Opcodes at or above `first_opcode` (until the
/// next range) are provided by `plugin`. Transcribed from CLEO5
/// `source/.OpcodeMap.csv` (ids are hex; the table is range-based).
pub(super) struct PluginRange
{
    pub(super) first_opcode: u16,
    pub(super) plugin: &'static str,
}

/// Plugin opcode_bytes ranges, ascending by `first_opcode`. `CLEO core` is the engine
/// itself (no plugin file); the rest correspond to bundled `.cleo` modules.
pub(super) const PLUGIN_RANGES: [PluginRange; PLUGIN_RANGE_COUNT] = [
    PluginRange {
        first_opcode: CLEO_CORE_FIRST_OPCODE,
        plugin: "CLEO core",
    },
    PluginRange {
        first_opcode: INPUT_FIRST_OPCODE,
        plugin: "Input",
    },
    PluginRange {
        first_opcode: DEBUGGER_FIRST_OPCODE,
        plugin: "DebugUtils",
    },
    PluginRange {
        first_opcode: IMGUI_FIRST_OPCODE,
        plugin: "ImGUI",
    },
    PluginRange {
        first_opcode: FILE_OPERATIONS_FIRST_OPCODE,
        plugin: "FileOperations",
    },
    PluginRange {
        first_opcode: MEMORY_OPERATIONS_FIRST_OPCODE,
        plugin: "MemoryOperations",
    },
    PluginRange {
        first_opcode: AUDIO_FIRST_OPCODE,
        plugin: "Audio",
    },
    PluginRange {
        first_opcode: TEXT_FIRST_OPCODE,
        plugin: "Text",
    },
    PluginRange {
        first_opcode: MATH_FIRST_OPCODE,
        plugin: "Math",
    },
    PluginRange {
        first_opcode: INI_FILES_FIRST_OPCODE,
        plugin: "IniFiles",
    },
    PluginRange {
        first_opcode: SPHERE_FIRST_OPCODE,
        plugin: "Sphere",
    },
];

/// The plugin extension owning `opcode_bytes`, i.e. the range with the greatest
/// `first_opcode` not exceeding it. `None` for opcodes below the plugin block.
pub(super) fn extension_for_opcode(opcode_bytes: u16) -> Option<&'static str>
{
    let mut found = None;
    for range in &PLUGIN_RANGES
    {
        if opcode_bytes >= range.first_opcode
        {
            found = Some(range.plugin);
        }
        else
        {
            break;
        }
    }
    return found;
}

/// The `.cleo` plugin file (stem) that provides a CSV extension, or `None` for
/// the CLEO core (no file) or an extension with no known bundled file.
pub(super) fn plugin_file_for_extension(extension: &str) -> Option<&'static str>
{
    return match extension
    {
        "Input" => Some("SA.Input"),
        "DebugUtils" => Some("SA.DebugUtils"),
        "FileOperations" => Some("SA.FileSystemOperations"),
        "MemoryOperations" => Some("SA.MemoryOperations"),
        "Audio" => Some("SA.Audio"),
        "Text" => Some("SA.Text"),
        "Math" => Some("SA.Math"),
        "IniFiles" => Some("SA.IniFiles"),
        // ImGUI/Sphere/CLEO core have no bundled SA.*.cleo mapping here.
        _ => None,
    };
}
