//! Host-validated semantic merge proposals from package plugins.
//!
//! A conflict where providers ship different copies may be semantically
//! mergeable even when the host cannot merge the format itself. A package
//! plugin declaring `semantic_merge` receives the target, winner and provider
//! bytes, and may return merged bytes. The host validates and bounds the
//! proposal; it does not write game files from this hook.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::prelude::{AppError, IndexedMod, Path, Serialize, locate_source_for_target};
use std::collections::BTreeSet;

/// Largest single provider copy sent to a semantic merger.
pub(crate) const MAX_SEMANTIC_MERGE_PROVIDER_BYTES: u64 = 2 * 1024 * 1024;

/// Largest merged result a semantic merger may return.
pub(crate) const MAX_SEMANTIC_MERGE_RESULT_BYTES: usize = 8 * 1024 * 1024;

/// One host-validated semantic merge result.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SemanticMergeProposal
{
    pub(crate) target: String,
    pub(crate) plugin: String,
    pub(crate) merged_sha256: String,
    pub(crate) merged_bytes: usize,
    pub(crate) merged_hex: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Content of one provider copy offered to a semantic merger.
pub(crate) struct SemanticMergeProvider
{
    pub(crate) mod_id: String,
    pub(crate) role: String,
    pub(crate) content: Option<Vec<u8>>,
    pub(crate) missing_reason: Option<String>,
}

/// Collect semantic merge proposals for `targets` from plugins declaring
/// `semantic_merge`.
pub(crate) fn collect_semantic_merge_proposals(
    plugins: &[ExternalPluginSpec],
    game_root: &Path,
    mods: &[IndexedMod],
    targets: &[(String, String, Vec<String>)],
) -> Result<Vec<SemanticMergeProposal>, AppError>
{
    let merging: Vec<&ExternalPluginSpec> = plugins
        .iter()
        .filter(|plugin| {
            return plugin.declares_operation(crate::capabilities::PluginOperation::SemanticMerge);
        })
        .collect();
    if merging.is_empty()
    {
        return Ok(Vec::new());
    }
    let mut proposals = Vec::new();
    for (target, winner, providers) in targets
    {
        let provider_contents: Vec<SemanticMergeProvider> = providers
            .iter()
            .map(|mod_id| {
                let indexed = mods.iter().find(|indexed| &indexed.id == mod_id);
                let source = indexed.and_then(|indexed| locate_source_for_target(indexed, target));
                let (content, reason) = match source
                {
                    None => (None, Some("source not found".to_string())),
                    Some(path) =>
                    {
                        match std::fs::metadata(&path)
                        {
                            Ok(metadata) if metadata.len() > MAX_SEMANTIC_MERGE_PROVIDER_BYTES =>
                            {
                                (None, Some("copy too large for semantic merge".to_string()))
                            }
                            Ok(_) => match std::fs::read(&path)
                            {
                                Ok(bytes) => (Some(bytes), None),
                                Err(err) => (None, Some(format!("read failed: {err}"))),
                            },
                            Err(err) => (None, Some(format!("read failed: {err}"))),
                        }
                    }
                };
                return SemanticMergeProvider {
                    mod_id: mod_id.clone(),
                    role: if mod_id == winner { "winner".to_string() } else { "loser".to_string() },
                    content,
                    missing_reason: reason,
                };
            })
            .collect();
        proposals.extend(invoke_semantic_merge_with_plugins(
            &merging,
            game_root,
            target,
            winner,
            &provider_contents,
        )?);
    }
    return Ok(proposals);
}

/// Invoke each semantic-merge plugin for one target and validate its proposal.
pub(crate) fn invoke_semantic_merge_with_plugins(
    plugins: &[&ExternalPluginSpec],
    game_root: &Path,
    target: &str,
    winner: &str,
    providers: &[SemanticMergeProvider],
) -> Result<Vec<SemanticMergeProposal>, AppError>
{
    let providers_json: Vec<serde_json::Value> = providers
        .iter()
        .map(|provider| {
            let content_hex = provider
                .content
                .as_ref()
                .map(|bytes| return CodecSet::encode_plugin_hex(bytes));
            return serde_json::json!({
                "mod_id": provider.mod_id,
                "role": provider.role,
                "bytes": provider.content.as_ref().map(Vec::len),
                "content_hex": content_hex,
                "note": provider.missing_reason,
            });
        })
        .collect();
    let payload = serde_json::json!({
        "target": target,
        "winner": winner,
        "providers": providers_json,
    });
    let mut proposals = Vec::new();
    let mut seen = BTreeSet::new();
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::SemanticMerge)
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` does not declare `semantic_merge`",
                plugin.id
            )));
        }
        let response = CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::SemanticMerge.id(),
            &payload,
        )?;
        let invalid = |reason: String| {
            return AppError::Usage(format!(
                "plugin `{}` semantic merge for `{target}`: {reason}",
                plugin.id
            ));
        };
        let Some(merged) = response.get("merged").and_then(serde_json::Value::as_bool) else
        {
            return Err(invalid("response must have a boolean `merged`".to_string()));
        };
        if !merged
        {
            continue;
        }
        let Some(content_hex) = response.get("content_hex").and_then(serde_json::Value::as_str)
        else
        {
            return Err(invalid("merged response must have a string `content_hex`".to_string()));
        };
        let bytes = CodecSet::decode_plugin_hex(content_hex)
            .map_err(|reason| return invalid(format!("`content_hex`: {reason}")))?;
        if bytes.len() > MAX_SEMANTIC_MERGE_RESULT_BYTES
        {
            return Err(invalid(format!(
                "merged content is {} bytes, above the {} byte limit",
                bytes.len(),
                MAX_SEMANTIC_MERGE_RESULT_BYTES
            )));
        }
        let notes = match response.get("notes")
        {
            None | Some(serde_json::Value::Null) => Vec::new(),
            Some(value) =>
            {
                let Some(items) = value.as_array() else
                {
                    return Err(invalid("`notes` must be an array of strings".to_string()));
                };
                let mut notes = Vec::with_capacity(items.len());
                for item in items
                {
                    let Some(note) = item.as_str() else
                    {
                        return Err(invalid("`notes` must be an array of strings".to_string()));
                    };
                    notes.push(note.to_string());
                }
                notes
            }
        };
        let merged_sha256 = crate::workspace::sha256_bytes(&bytes);
        let key = format!("{}:{target}:{merged_sha256}", plugin.id);
        if !seen.insert(key)
        {
            continue;
        }
        proposals.push(SemanticMergeProposal {
            target: target.to_string(),
            plugin: plugin.id.as_str().to_string(),
            merged_sha256,
            merged_bytes: bytes.len(),
            merged_hex: content_hex.to_string(),
            notes,
        });
    }
    return Ok(proposals);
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
                mod_id: "alpha".to_string(),
                role: "winner".to_string(),
                content: Some(b"winner".to_vec()),
                missing_reason: None,
            },
            SemanticMergeProvider {
                mod_id: "beta".to_string(),
                role: "loser".to_string(),
                content: Some(b"loser".to_vec()),
                missing_reason: None,
            },
        ];
    }

    #[test]
    fn a_semantic_merge_plugin_returns_validated_merged_bytes()
    {
        let root = test_fixture_root("semantic-merge-plugin");
        let plugin = stub_plugin(
            &root.join("plugin"),
            "seventh.merge",
            &["semantic_merge"],
            r#"{"merged":true,"content_hex":"6d6572676564","notes":["combined settings"]}"#,
        );
        let proposals = invoke_semantic_merge_with_plugins(
            &[&plugin],
            &root,
            "data/handling.cfg",
            "alpha",
            &providers(),
        )
        .expect("semantic merge plugin validates");
        assert_eq!(proposals.len(), 1);
        let proposal = &proposals[0];
        assert_eq!(proposal.target, "data/handling.cfg");
        assert_eq!(proposal.plugin, "seventh.merge");
        assert_eq!(proposal.merged_bytes, 6);
        assert_eq!(proposal.merged_hex, "6d6572676564");
        assert_eq!(proposal.notes, vec!["combined settings".to_string()]);

        let abstain = stub_plugin(
            &root.join("abstain"),
            "seventh.abstain-merge",
            &["semantic_merge"],
            r#"{"merged":false}"#,
        );
        assert!(
            invoke_semantic_merge_with_plugins(
                &[&abstain],
                &root,
                "data/handling.cfg",
                "alpha",
                &providers(),
            )
            .expect("abstaining plugin is valid")
            .is_empty()
        );
        let bad_hex = stub_plugin(
            &root.join("bad-hex"),
            "seventh.bad-merge",
            &["semantic_merge"],
            r#"{"merged":true,"content_hex":"not-hex"}"#,
        );
        let error = invoke_semantic_merge_with_plugins(
            &[&bad_hex],
            &root,
            "data/handling.cfg",
            "alpha",
            &providers(),
        )
        .expect_err("invalid merged hex is refused");
        assert!(error.to_string().contains("content_hex"), "{error}");
        remove_fixture_tree(&root);
    }
}
