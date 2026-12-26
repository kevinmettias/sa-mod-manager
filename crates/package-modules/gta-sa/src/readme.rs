//! The `readme_compatibility` operation: which game versions a readme names.

use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

pub(crate) fn readme_compatibility(request: &Value) -> Value
{
    let adapter = request_text(request, "adapter");
    let name = request_text(request, "name");
    let text = request_text(request, "text");
    let Some(parsed) = sa_mod_manager_gta_sa_readme::compat_from_readme_text(name, text) else
    {
        return json!({ "compatibility": null });
    };
    let range = |statement: sa_mod_manager_gta_sa_readme::ReadmeStatement| {
        return json!({
            "adapter": adapter,
            "variants": statement.variants,
            "label": statement.label,
        });
    };
    return json!({
        "compatibility": {
            "supported": parsed.supported.into_iter().map(range).collect::<Vec<_>>(),
            "unsupported": parsed.unsupported.into_iter().map(range).collect::<Vec<_>>(),
            "mode": "warn",
            "origin": "readme",
            "confidence": parsed.confidence,
            "evidence": parsed.evidence,
            "confirmed": false,
        }
    });
}
