//! The SCM opcode database parsed from CLEO's `sa.json`: each masked opcode id's parameter signature.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_DATABASE_BYTES: u64 = 4 * 1024 * 1024;

fn read_capped_text(path: &Path) -> Option<String>
{
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_DATABASE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_DATABASE_BYTES
    {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    return Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string());
}

pub(super) const OPCODE_ID_RADIX: u32 = 16;

pub(super) const OPCODE_NOT_FLAG_MASK: u16 = 0x7FFF;

/// Load and parse the opcode_bytes database from `CLEO/.config/sa.json`. Tolerant of
/// unknown fields and shapes: any entry missing an id/params is simply skipped.
/// Returns `None` if the file is absent or not valid JSON.
pub fn load_opcode_db(sa_json_path: &Path) -> Option<ScriptOpcodeDatabase>
{
    let text = read_capped_text(sa_json_path)?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let mut opcodes = BTreeMap::new();
    for extension in value.get("extensions")?.as_array()?
    {
        let Some(commands) = extension.get("commands").and_then(|command_value| command_value.as_array()) else {
            continue;
        };
        for command in commands
        {
            let Some(id) = command
                .get("id")
                .and_then(|id| id.as_str())
                .and_then(|id| u16::from_str_radix(id, OPCODE_ID_RADIX).ok())
            else {
                continue;
            };
            let num_params = command
                .get("num_params")
                .and_then(|number| number.as_u64())
                .unwrap_or(0) as u16;
            let is_variadic = command
                .get("attrs")
                .and_then(|attrs| attrs.get("is_variadic"))
                .and_then(|flag| flag.as_bool())
                .unwrap_or(false);
            opcodes.insert(
                id & OPCODE_NOT_FLAG_MASK,
                OpcodeSignature {
                    num_params,
                    is_variadic,
                },
            );
        }
    }
    return Some(ScriptOpcodeDatabase { opcodes });
}

/// An opcode_bytes's signature, enough to skip its arguments: how many parameters it
/// takes, and whether that count is variable (terminated by a `0x00` byte).
pub(super) struct OpcodeSignature
{
    pub(super) num_params: u16,
    pub(super) is_variadic: bool,
}

/// The SCM opcode_bytes database, parsed from `sa.json`: masked opcode_bytes id → signature.
pub struct ScriptOpcodeDatabase
{
    pub(super) opcodes: BTreeMap<u16, OpcodeSignature>,
}

impl ScriptOpcodeDatabase
{
    #[cfg(test)]
    pub(super) fn from_pairs(pairs: &[(u16, u16, bool)]) -> Self
    {
        let opcodes = pairs
            .iter()
            .map(|(id, num_params, is_variadic)| {
                (
                    id & OPCODE_NOT_FLAG_MASK,
                    OpcodeSignature {
                        num_params: *num_params,
                        is_variadic: *is_variadic,
                    },
                )
            })
            .collect();
        return Self { opcodes };
    }

    pub(super) fn get(&self, opcode_bytes: u16) -> Option<&OpcodeSignature>
    {
        return self.opcodes.get(&opcode_bytes);
    }
}
