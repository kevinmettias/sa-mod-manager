//! Which doctor answers each game package's `diagnose` plugin while the
//! packages still share one module.
//!
//! The plugin ids are the packages' own, from their `plugins.toml`: the host
//! passes the declared id through and never reads it.

use crate::games;
use serde_json::{Value, json};

/// Answer one `diagnose` request with the doctor its `plugin_id` names.
pub fn diagnose(request: &Value) -> Value
{
    let plugin_id = request.get("plugin_id").and_then(Value::as_str).unwrap_or_default();
    return match plugin_id
    {
        "gta-sa.diagnose" => games::grand_theft_auto_san_andreas(request),
        "gta-iv.diagnose" => games::grand_theft_auto_iv(request),
        "gta-v.diagnose" => games::grand_theft_auto_v(request),
        "saints-row-2.diagnose" => games::saints_row_2(request),
        "saints-row-3.diagnose" => games::saints_row_3(request),
        "saints-row-3-remastered.diagnose" => games::saints_row_3_remastered(request),
        _ => json!({ "error": format!("no doctor is built in for plugin `{plugin_id}`") }),
    };
}
