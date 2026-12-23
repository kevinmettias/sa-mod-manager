//! Guest JSON operations for the package-declared save editor plugin.

use serde_json::{Value, json};

use super::{decode_hex, encode_hex};

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn request_bytes(request: &Value, key: &str) -> Result<Vec<u8>, Value>
{
    let Some(text) = request.get(key).and_then(Value::as_str) else
    {
        return Err(json!({ "error": format!("save_codec requires `{key}`") }));
    };
    return decode_hex(text)
        .ok_or_else(|| return json!({ "error": format!("save_codec `{key}` is not valid hex") }));
}

fn error_json(error: impl std::fmt::Display) -> Value
{
    return json!({ "error": error.to_string() });
}

fn parse(bytes: Vec<u8>) -> Result<sa_mod_manager_gta_sa_save::SaSaveFile, Value>
{
    return sa_mod_manager_gta_sa_save::SaSaveFile::parse(bytes).map_err(error_json);
}

fn edits_from_request(request: &Value) -> Vec<(String, String)>
{
    return request
        .get("edits")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let pair = item.as_array()?;
                    return Some((
                        pair.first()?.as_str()?.to_string(),
                        pair.get(1)?.as_str()?.to_string(),
                    ));
                })
                .collect()
        })
        .unwrap_or_default();
}

pub(super) fn handle(request: &Value) -> Value
{
    let action = request_text(request, "action");
    return match action
    {
        "parse_save" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            let blocks: Vec<Value> = save
                .blocks
                .iter()
                .map(|block| {
                    return json!({
                        "number": block.number,
                        "name": block.name,
                        "payload_offset": block.payload_offset,
                        "length": block.length,
                        "gap_after": block.gap_after,
                    });
                })
                .collect();
            json!({
                "blocks": blocks,
                "padding_start": save.padding_start,
                "notes": save.notes,
                "checksum_ok": save.checksum_ok(),
                "stored_checksum": save.stored_checksum(),
            })
        }
        "dump_save" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            serde_json::to_value(sa_mod_manager_gta_sa_save::SaSaveDump::read(&save))
                .unwrap_or_else(error_json)
        }
        "enumerate_resolved" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            let mut entries = Vec::new();
            for entry in sa_mod_manager_gta_sa_save::enumerate(&save)
            {
                let Ok(field) = sa_mod_manager_gta_sa_save::resolve(&save, &entry.address) else
                {
                    continue;
                };
                entries.push(json!({
                    "address": entry.address,
                    "value": entry.value,
                    "field": field,
                }));
            }
            json!({ "entries": entries })
        }
        "resolve" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            let address = request_text(request, "address");
            match sa_mod_manager_gta_sa_save::resolve(&save, address)
            {
                Ok(field) => serde_json::to_value(field).unwrap_or_else(error_json),
                Err(error) => error_json(error),
            }
        }
        "preset_list" =>
        {
            json!({
                "presets": sa_mod_manager_gta_sa_save::editor::presets::PRESETS
                    .iter()
                    .map(|preset| return json!({
                        "name": preset.name,
                        "description": preset.description,
                    }))
                    .collect::<Vec<_>>(),
            })
        }
        "preset_edits" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            match sa_mod_manager_gta_sa_save::preset_edits(&save, request_text(request, "name"))
            {
                Ok(edits) => json!({
                    "edits": edits.iter().map(|(a, v)| return json!([a, v])).collect::<Vec<_>>(),
                }),
                Err(error) => error_json(error),
            }
        }
        "apply_edits" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let mut save = match parse(bytes)
            {
                Ok(save) => save,
                Err(error) => return error,
            };
            let edits = edits_from_request(request);
            match sa_mod_manager_gta_sa_save::edit_save_bytes(&mut save, &edits)
            {
                Ok(changes) => json!({
                    "bytes_hex": encode_hex(&save.bytes),
                    "changes": changes,
                    "notes": save.notes,
                }),
                Err(error) => error_json(error),
            }
        }
        "copy_state" =>
        {
            let source = match request_bytes(request, "source_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let target = match request_bytes(request, "target_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let blocks: Vec<usize> = request
                .get("blocks")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .filter_map(Value::as_u64)
                        .filter_map(|value| usize::try_from(value).ok())
                        .collect();
                })
                .unwrap_or_default();
            let prefixes: Vec<String> = request
                .get("prefixes")
                .and_then(Value::as_array)
                .map(|items| return items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            match sa_mod_manager_gta_sa_save::copy_state_bytes(&source, &target, &blocks, &prefixes)
            {
                Ok((bytes, copied, notes)) => json!({
                    "bytes_hex": encode_hex(&bytes),
                    "copied": copied,
                    "notes": notes,
                }),
                Err(error) => error_json(error),
            }
        }
        "open_document" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let label = request_text(request, "label");
            match sa_mod_manager_gta_sa_save::open_save_document_bytes(bytes, label)
            {
                Ok(document) =>
                {
                    json!({ "name": document.name(), "money": document.money() })
                }
                Err(error) => error_json(error),
            }
        }
        "edit_document" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            let label = request_text(request, "label");
            let mut document =
                match sa_mod_manager_gta_sa_save::open_save_document_bytes(bytes, label)
                {
                    Ok(document) => document,
                    Err(error) => return error_json(error),
                };
            if let Some(name) = request.get("name").and_then(Value::as_str)
            {
                if let Err(error) = document.set_name(name)
                {
                    return error_json(error);
                }
            }
            if let Some(money) = request.get("money").and_then(Value::as_i64)
            {
                if let Err(error) = document.set_money(money)
                {
                    return error_json(error);
                }
            }
            let bytes = document.to_bytes();
            json!({
                "bytes_hex": encode_hex(&bytes),
                "name": document.name(),
                "money": document.money(),
            })
        }
        "rewrite_checksum" =>
        {
            let mut bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            match sa_mod_manager_gta_sa_save::editor::edit::refresh_checksum(&mut bytes)
            {
                Ok(()) => json!({ "bytes_hex": encode_hex(&bytes) }),
                Err(error) => error_json(error),
            }
        }
        "verify_bytes" =>
        {
            let bytes = match request_bytes(request, "bytes_hex")
            {
                Ok(bytes) => bytes,
                Err(error) => return error,
            };
            match parse(bytes)
            {
                Ok(save) => json!({ "checksum_ok": save.checksum_ok(), "notes": save.notes }),
                Err(error) => error,
            }
        }
        _ => json!({ "error": format!("unknown save_codec action `{action}`") }),
    };
}
