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
fn every_strategy_concern_operation_matches_its_plugin_operation_and_is_invoked()
{
    let pairs = [
        (StrategyConcern::Deployment, PluginOperation::ResolveDeployment),
        (StrategyConcern::Launch, PluginOperation::ResolveLaunch),
        (StrategyConcern::Conflicts, PluginOperation::ResolveConflicts),
        (StrategyConcern::LoadOrder, PluginOperation::ResolveLoadOrder),
        (StrategyConcern::Placement, PluginOperation::ResolvePlacement),
        (StrategyConcern::Saves, PluginOperation::ResolveSaves),
        (StrategyConcern::Bootstrap, PluginOperation::ResolveBootstrap),
    ];
    assert_eq!(pairs.len(), StrategyConcern::ALL.len());
    let source_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = collect_files_recursive(&source_root).expect("collect source files");
    let mut invocation_sources = String::new();
    for file in files
    {
        let text = fs::read_to_string(&file).unwrap_or_default();
        if text.contains("invoke_plugin(")
        {
            invocation_sources.push_str(&text);
            invocation_sources.push('\n');
        }
    }
    for (concern, operation) in pairs
    {
        assert_eq!(concern.operation(), operation.id());
        let expression = format!("PluginOperation::{operation:?}.id()");
        assert!(
            invocation_sources.contains(&expression),
            "strategy concern `{concern}` declares operation `{}` but no production `invoke_plugin` call uses `{expression}`",
            concern.operation()
        );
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
