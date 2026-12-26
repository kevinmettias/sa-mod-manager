//! The `semantic_merge` plugin protocol: what a merger is asked, and what the host accepts as its answer.
//!
//! A package plugin declaring `semantic_merge` receives one shared target with
//! every provider's bytes in load order, and may return merged bytes. The
//! answer is untrusted: the host bounds and validates it here. Which targets
//! are asked about, and where an answer is deployed, is decided in
//! [`super::merge_deployment`].

use crate::adapter_codecs::CodecSet;
use crate::capabilities::PluginOperation;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::prelude::{AppError, Path, sha256_file};

/// Largest single provider copy sent to a semantic merger.
pub(crate) const MAX_SEMANTIC_MERGE_PROVIDER_BYTES: u64 = 2 * 1024 * 1024;

/// Largest merged result a semantic merger may return.
pub(crate) const MAX_SEMANTIC_MERGE_RESULT_BYTES: usize = 8 * 1024 * 1024;

/// Plugins send bytes as two hex digits each.
const HEX_DIGITS_PER_BYTE: usize = 2;

/// How every Windows program image starts, whatever its file is called.
const PROGRAM_IMAGE_MAGIC: &[u8] = b"MZ";

/// Merged bytes the host accepted, and the plugins that returned them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SemanticMerge
{
    /// Every plugin that returned these bytes, in declaration order.
    pub(crate) plugins: Vec<String>,
    pub(crate) content: Vec<u8>,
    pub(crate) sha256: String,
    pub(crate) notes: Vec<String>,
}

/// One provider copy offered to a semantic merger.
pub(crate) struct SemanticMergeProvider
{
    pub(crate) mod_id: String,
    pub(crate) content: Vec<u8>,
}

/// One shared target and the copies its mods provide, in load order.
pub(crate) struct SemanticMergeRequest<'a>
{
    pub(crate) target: &'a str,
    pub(crate) winner: &'a str,
    pub(crate) providers: &'a [SemanticMergeProvider],
}

impl SemanticMergeRequest<'_>
{
    fn payload(&self) -> serde_json::Value
    {
        let providers: Vec<serde_json::Value> = self
            .providers
            .iter()
            .map(|provider| {
                let role = if provider.mod_id == self.winner { "winner" } else { "loser" };
                return serde_json::json!({
                    "mod_id": provider.mod_id,
                    "role": role,
                    "bytes": provider.content.len(),
                    "content_hex": CodecSet::encode_plugin_hex(&provider.content),
                });
            })
            .collect();
        return serde_json::json!({
            "target": self.target,
            "winner": self.winner,
            "providers": providers,
        });
    }
}

/// The loaded plugins that can merge. An ordinary install has none, and every
/// caller stops there before it reads a single file.
pub(crate) fn merging_plugins(context: &crate::game::GameContext) -> Vec<&ExternalPluginSpec>
{
    let Some(spec) = context.plugins_spec() else
    {
        return Vec::new();
    };
    return spec
        .plugins
        .iter()
        .filter(|plugin| return plugin.declares_operation(PluginOperation::SemanticMerge))
        .collect();
}

/// The identity of the plugins a merge depends on, or `None` when none is
/// loaded. An updated merger can return other bytes for the same mods, so what
/// was deployed with the earlier one is no longer what a deployment makes.
pub(crate) fn merging_plugins_revision(game_root: &Path) -> Option<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let plugins = merging_plugins(&context);
    if plugins.is_empty()
    {
        return None;
    }
    let lines: Vec<String> = plugins
        .iter()
        .map(|plugin| {
            let module = sha256_file(&plugin.module_path).unwrap_or_else(|_| "unreadable".to_string());
            return format!("{}|{}|{module}", plugin.id, plugin.contract);
        })
        .collect();
    return Some(lines.join("\n"));
}

/// Whether bytes are a Windows program image: an executable, a library or a
/// loader plugin under any extension. No plugin decides what code the game runs.
pub(crate) fn is_program_image(content: &[u8]) -> bool
{
    return content.starts_with(PROGRAM_IMAGE_MAGIC);
}

/// Ask every plugin to merge one target. `None` means each of them declined.
/// Plugins that return the same bytes agree; two that return different bytes
/// are refused, because the host cannot tell which one the user wants.
pub(crate) fn merge_with_plugins(
    plugins: &[&ExternalPluginSpec],
    game_root: &Path,
    request: &SemanticMergeRequest<'_>,
) -> Result<Option<SemanticMerge>, AppError>
{
    let payload = request.payload();
    let mut agreed: Option<SemanticMerge> = None;
    for plugin in plugins
    {
        let Some(answer) = merge_with_plugin(plugin, game_root, &payload)? else
        {
            continue;
        };
        let Some(earlier) = agreed.as_mut() else
        {
            agreed = Some(answer);
            continue;
        };
        if earlier.content != answer.content
        {
            return Err(AppError::Usage(format!(
                "plugins `{}` and `{}` return different merged bytes, so the merge is ambiguous; store a winner for the target or remove one of the packages",
                earlier.plugins.join("`, `"),
                plugin.id
            )));
        }
        earlier.plugins.extend(answer.plugins);
        earlier.notes.extend(answer.notes);
    }
    return Ok(agreed);
}

fn merge_with_plugin(
    plugin: &ExternalPluginSpec,
    game_root: &Path,
    payload: &serde_json::Value,
) -> Result<Option<SemanticMerge>, AppError>
{
    let response = CodecSet::invoke_plugin(
        plugin,
        game_root,
        PluginOperation::SemanticMerge.id(),
        payload,
    )?;
    return validated_answer(plugin, &response).map_err(|reason| {
        return AppError::Usage(format!(
            "plugin `{}` returned an invalid semantic merge: {reason}",
            plugin.id
        ));
    });
}

fn validated_answer(
    plugin: &ExternalPluginSpec,
    response: &serde_json::Value,
) -> Result<Option<SemanticMerge>, String>
{
    let Some(merged) = response.get("merged").and_then(serde_json::Value::as_bool) else
    {
        return Err("response must have a boolean `merged`".to_string());
    };
    if !merged
    {
        return Ok(None);
    }
    let Some(content_hex) = response.get("content_hex").and_then(serde_json::Value::as_str) else
    {
        return Err("merged response must have a string `content_hex`".to_string());
    };
    let bytes = content_hex.len() / HEX_DIGITS_PER_BYTE;
    if bytes > MAX_SEMANTIC_MERGE_RESULT_BYTES
    {
        return Err(format!(
            "merged content is {bytes} bytes, above the {MAX_SEMANTIC_MERGE_RESULT_BYTES} byte limit"
        ));
    }
    let content = CodecSet::decode_plugin_hex(content_hex)
        .map_err(|reason| return format!("`content_hex`: {reason}"))?;
    if is_program_image(&content)
    {
        return Err("merged content is a program image".to_string());
    }
    return Ok(Some(SemanticMerge {
        plugins: vec![plugin.id.as_str().to_string()],
        sha256: crate::workspace::sha256_bytes(&content),
        content,
        notes: validated_notes(response)?,
    }));
}

fn validated_notes(response: &serde_json::Value) -> Result<Vec<String>, String>
{
    let items = match response.get("notes")
    {
        None | Some(serde_json::Value::Null) => return Ok(Vec::new()),
        Some(value) => value.as_array(),
    };
    return items
        .and_then(|items| {
            return items
                .iter()
                .map(|item| return item.as_str().map(str::to_string))
                .collect::<Option<Vec<String>>>();
        })
        .ok_or_else(|| return "`notes` must be an array of strings".to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

    fn providers() -> Vec<SemanticMergeProvider>
    {
        return vec![
            SemanticMergeProvider {
                mod_id: "beta".to_string(),
                content: b"loser".to_vec(),
            },
            SemanticMergeProvider {
                mod_id: "alpha".to_string(),
                content: b"winner".to_vec(),
            },
        ];
    }

    fn merge(responses: &[&str]) -> Result<Option<SemanticMerge>, AppError>
    {
        let root = test_fixture_root("semantic-merge-plugin");
        let plugins: Vec<ExternalPluginSpec> = responses
            .iter()
            .zip(["seventh.first-merge", "seventh.second-merge"])
            .map(|(response, id)| return stub_plugin(&root.join(id), id, &["semantic_merge"], response))
            .collect();
        let answer = merge_with_plugins(
            &plugins.iter().collect::<Vec<_>>(),
            &root,
            &SemanticMergeRequest {
                target: "data/handling.cfg",
                winner: "alpha",
                providers: &providers(),
            },
        );
        remove_fixture_tree(&root);
        return answer;
    }

    #[test]
    fn providers_are_sent_in_load_order_with_their_roles()
    {
        let request = SemanticMergeRequest {
            target: "data/handling.cfg",
            winner: "alpha",
            providers: &providers(),
        };
        assert_eq!(
            request.payload(),
            serde_json::json!({
                "target": "data/handling.cfg",
                "winner": "alpha",
                "providers": [
                    {"mod_id": "beta", "role": "loser", "bytes": 5, "content_hex": "6c6f736572"},
                    {"mod_id": "alpha", "role": "winner", "bytes": 6, "content_hex": "77696e6e6572"},
                ],
            })
        );
    }

    #[test]
    fn a_semantic_merge_plugin_returns_validated_merged_bytes()
    {
        let merged = merge(&[r#"{"merged":true,"content_hex":"6d6572676564","notes":["combined settings"]}"#])
            .expect("the answer is valid")
            .expect("the plugin merged");
        assert_eq!(merged.plugins, vec!["seventh.first-merge".to_string()]);
        assert_eq!(merged.content, b"merged");
        assert_eq!(merged.sha256, crate::workspace::sha256_bytes(b"merged"));
        assert_eq!(merged.notes, vec!["combined settings".to_string()]);
        assert_eq!(merge(&[r#"{"merged":false}"#]).expect("declining is valid"), None);
    }

    #[test]
    fn a_malformed_semantic_merge_answer_is_refused()
    {
        for (response, expected) in [
            (r#"{"merged":"yes"}"#, "boolean `merged`"),
            (r#"{"merged":true}"#, "string `content_hex`"),
            (r#"{"merged":true,"content_hex":"not-hex"}"#, "`content_hex`"),
            (r#"{"merged":true,"content_hex":"61","notes":[1]}"#, "`notes`"),
            (r#"{"merged":true,"content_hex":"4d5a9000"}"#, "program image"),
        ]
        {
            let error = merge(&[response]).expect_err("a malformed answer is refused").to_string();
            assert!(
                error.contains(expected) && error.contains("seventh.first-merge"),
                "{response}: {error}"
            );
        }
    }

    #[test]
    fn plugins_may_agree_but_two_different_merges_are_ambiguous()
    {
        let same = r#"{"merged":true,"content_hex":"61"}"#;
        let agreed = merge(&[same, same]).expect("agreeing plugins").expect("merged");
        assert_eq!(agreed.plugins, vec!["seventh.first-merge".to_string(), "seventh.second-merge".to_string()]);
        let one = merge(&[r#"{"merged":false}"#, same]).expect("one declines").expect("merged");
        assert_eq!(one.plugins, vec!["seventh.second-merge".to_string()]);
        let error = merge(&[same, r#"{"merged":true,"content_hex":"62"}"#])
            .expect_err("different bytes are ambiguous")
            .to_string();
        assert!(
            error.contains("ambiguous") && error.contains("seventh.first-merge") && error.contains("seventh.second-merge"),
            "{error}"
        );
    }
}
