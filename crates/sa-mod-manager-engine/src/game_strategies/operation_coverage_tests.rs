//! Every strategy a package can put in a plugin is one the program really asks that plugin about.

use crate::capabilities::PluginOperation;
use crate::prelude::*;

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
    let repository = crate::test_support::repository_root();
    let files: Vec<PathBuf> = ["src", "crates/sa-mod-manager-engine/src", "crates/sa-mod-manager-packages/src"]
        .iter()
        .map(|folder| return repository.join(folder))
        .filter(|folder| return folder.is_dir())
        .flat_map(|folder| return collect_files_recursive(&folder).expect("collect source files"))
        .collect();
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
