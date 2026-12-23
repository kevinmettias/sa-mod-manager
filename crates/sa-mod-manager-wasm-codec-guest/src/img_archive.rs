//! Guest JSON operations for the package-declared IMG archive plugin.

use serde_json::{Value, json};

use super::encode_hex;

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn path(request: &Value, key: &str) -> std::path::PathBuf
{
    return std::path::PathBuf::from(request_text(request, key).replace('\\', "/"));
}

fn error_json(error: impl std::fmt::Display) -> Value
{
    return json!({ "error": error.to_string() });
}

fn plan_json(plan: sa_mod_manager_gta_sa_img::plan::ArchivePlan) -> Value
{
    return json!({
        "prefix_hex": encode_hex(&plan.prefix),
        "segments": plan.segments,
        "payload_bytes": plan.payload_bytes,
        "sectors": plan.sectors,
        "replaced": plan.replaced,
        "entries": plan.entries,
        "entry": plan.entry,
    });
}

pub(super) fn handle(request: &Value) -> Value
{
    let root = request_text(request, "root").replace('\\', "/");
    sa_mod_manager_file_system::sandbox_fs::configure_root(std::path::Path::new(&root));
    let action = request_text(request, "action");
    return match action
    {
        "inspect" =>
        {
            let limit = request.get("limit").and_then(Value::as_u64).unwrap_or(0) as usize;
            let filter = request.get("filter").and_then(Value::as_str);
            match sa_mod_manager_gta_sa_img::inspect_img_archive(&path(request, "path"), limit, filter)
            {
                Ok(info) => serde_json::to_value(info).unwrap_or_else(error_json),
                Err(error) => error_json(error),
            }
        }
        "verify" =>
        {
            match sa_mod_manager_gta_sa_img::verify_img_archive(&path(request, "path"))
            {
                Ok(verification) => serde_json::to_value(verification).unwrap_or_else(error_json),
                Err(error) => error_json(error),
            }
        }
        "plan_extract" =>
        {
            match sa_mod_manager_gta_sa_img::plan::plan_extract(
                &path(request, "path"),
                request_text(request, "entry"),
            )
            {
                Ok((offset, length, entry)) => json!({
                    "offset": offset,
                    "length": length,
                    "entry": entry,
                }),
                Err(error) => error_json(error),
            }
        }
        "plan_replace" =>
        {
            let payload_bytes = request.get("payload_bytes").and_then(Value::as_u64).unwrap_or(0);
            match sa_mod_manager_gta_sa_img::plan::plan_replace(
                &path(request, "path"),
                request_text(request, "entry"),
                payload_bytes,
            )
            {
                Ok(plan) => plan_json(plan),
                Err(error) => error_json(error),
            }
        }
        "plan_remove" =>
        {
            match sa_mod_manager_gta_sa_img::plan::plan_remove(
                &path(request, "path"),
                request_text(request, "entry"),
            )
            {
                Ok(plan) => plan_json(plan),
                Err(error) => error_json(error),
            }
        }
        "verify_replace" =>
        {
            let payload_bytes = request.get("payload_bytes").and_then(Value::as_u64).unwrap_or(0);
            match sa_mod_manager_gta_sa_img::plan::verify_replacement(
                &path(request, "source"),
                &path(request, "output"),
                request_text(request, "entry"),
                payload_bytes,
                request_text(request, "payload_sha256"),
            )
            {
                Ok(()) => json!({ "ok": true }),
                Err(error) => error_json(error),
            }
        }
        "verify_remove" =>
        {
            match sa_mod_manager_gta_sa_img::plan::verify_removal(
                &path(request, "source"),
                &path(request, "output"),
                request_text(request, "entry"),
            )
            {
                Ok(()) => json!({ "ok": true }),
                Err(error) => error_json(error),
            }
        }
        _ => json!({ "error": format!("unknown img_archive action `{action}`") }),
    };
}
