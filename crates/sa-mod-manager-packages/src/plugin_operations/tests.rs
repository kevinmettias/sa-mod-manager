//! The typed plugin operation catalogue and its link to strategy execution.

use super::*;

#[test]
fn every_plugin_operation_has_a_unique_round_tripping_id()
{
    let mut ids = BTreeSet::new();
    for operation in PluginOperation::ALL
    {
        let id = operation.id();
        assert!(!id.is_empty(), "{operation:?} has an empty id");
        assert!(ids.insert(id), "duplicate plugin operation id `{id}`");
        assert_eq!(PluginOperation::from_id(id), Some(operation));
        assert_eq!(operation.to_string(), id);
    }
}

#[test]
fn plugin_contract_covers_proposal_decision_and_merge_extensions()
{
    let ids: Vec<&str> = PluginOperation::ALL.into_iter().map(PluginOperation::id).collect();
    assert!(
        ids.iter().any(|id| return id.starts_with("propose_")),
        "the plugin contract exposes no operation proposal hook: {ids:?}"
    );
    assert!(
        ids.iter()
            .any(|id| return id.starts_with("resolve_") || id.starts_with("discover_")),
        "the plugin contract exposes no discovery/strategy resolution hook: {ids:?}"
    );
    assert!(
        ids.iter().any(|id| return id.contains("merge") || id.contains("transform")),
        "the plugin contract exposes no merge/transform hook: {ids:?}"
    );
}
