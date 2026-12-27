//! Package-plugin proposed install operations, appended to a plan after the
//! host's own analysis and validated against the analyzed package and the
//! game's placement policy.

use crate::capabilities::package_store::ExternalPluginSpec;
use crate::prelude::*;

/// Ask loaded package plugins declaring `propose_operations` for extra install
/// operations and append the host-validated operations to `plan`.
pub(crate) fn add_plugin_proposed_operations(
    game_root: &Path,
    report: &PackageReport,
    plan: &mut InstallPlan,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    // A malformed package-contributed placement policy is refused even when
    // no plugin declares an operation proposal, so no plan falls back silently.
    context.try_placement_spec()?;
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    let install_root = if report.package.is_dir()
    {
        report.package.as_path()
    }
    else
    {
        game_root
    };
    return propose_operations_with_plugins(
        &spec.plugins,
        install_root,
        game_root,
        report,
        plan,
    );
}

/// Invoke the supplied plugins directly. Split from the loaded-package lookup
/// so tests can exercise plugin validation without constructing package roots.
pub(crate) fn propose_operations_with_plugins(
    plugins: &[ExternalPluginSpec],
    install_root: &Path,
    game_root: &Path,
    report: &PackageReport,
    plan: &mut InstallPlan,
) -> Result<(), AppError>
{
    let proposing: Vec<&ExternalPluginSpec> = plugins
        .iter()
        .filter(|plugin| {
            return plugin.declares_operation(crate::capabilities::PluginOperation::ProposeOperations);
        })
        .collect();
    if proposing.is_empty()
    {
        return Ok(());
    }
    let entries: Vec<serde_json::Value> = report
        .entries
        .iter()
        .map(|entry| {
            return serde_json::json!({
                "path": entry.path,
                "is_dir": entry.is_dir,
                "size": entry.size,
            });
        })
        .collect();
    let existing: Vec<serde_json::Value> = plan
        .operations
        .iter()
        .map(|operation| {
            return serde_json::json!({
                "source_root": operation.source_root,
                "target_kind": operation.target_kind.to_string(),
                "target_root": operation.target_root.display().to_string(),
                "file_count": operation.file_count,
                "total_bytes": operation.total_bytes,
                "optional": operation.optional,
            });
        })
        .collect();
    let placement = PlanPlacement::resolve(game_root);
    let mut seen: BTreeSet<(String, String, String)> = plan
        .operations
        .iter()
        .map(|operation| {
            return (
                normalize_path(&operation.source_root).to_ascii_lowercase(),
                normalize_path(&operation.target_root.display().to_string()).to_ascii_lowercase(),
                operation.target_kind.to_string(),
            );
        })
        .collect();
    for plugin in proposing
    {
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            install_root,
            crate::capabilities::PluginOperation::ProposeOperations.id(),
            &serde_json::json!({
                "package": plan.package_id,
                "entries": entries,
                "operations": existing,
            }),
        )?;
        let invalid = |reason: String| {
            return AppError::Usage(format!(
                "plugin `{}` proposed operations: {reason}",
                plugin.id
            ));
        };
        let Some(operations) = response.get("operations").and_then(serde_json::Value::as_array)
        else
        {
            return Err(invalid("response must have an `operations` array".to_string()));
        };
        for proposed in operations
        {
            let Some(object) = proposed.as_object() else
            {
                return Err(invalid("each proposed operation must be an object".to_string()));
            };
            let Some(source_root_text) = object.get("source_root").and_then(serde_json::Value::as_str)
            else
            {
                return Err(invalid("each proposed operation needs a string `source_root`".to_string()));
            };
            let relative = crate::parsing::path_from_package_root(source_root_text)
                .map_err(|reason| {
                    return invalid(format!("source_root `{source_root_text}`: {reason}"));
                })?;
            let source_root = if relative.as_os_str().is_empty()
            {
                ".".to_string()
            }
            else
            {
                relative.to_string_lossy().replace('\\', "/")
            };
            let stats = source_stats(report, &source_root);
            if stats.0 == 0
            {
                return Err(invalid(format!(
                    "proposed source_root `{source_root}` names no files in package `{}`",
                    plan.package_id
                )));
            }
            let Some(target_kind_text) = object.get("target_kind").and_then(serde_json::Value::as_str)
            else
            {
                return Err(invalid("each proposed operation needs a string `target_kind`".to_string()));
            };
            let target_kind = match target_kind_text.trim()
            {
                "direct-managed" => TargetKind::DIRECT_MANAGED,
                "bootstrap" => {
                    return Err(invalid(
                        "a proposed operation cannot target bootstrap runtime files".to_string(),
                    ));
                }
                other =>
                {
                    let id = DestinationId::parse(other).map_err(|reason| {
                        return invalid(format!("target_kind `{other}`: {reason}"));
                    })?;
                    if !placement.has_destination(id.as_str())
                    {
                        return Err(invalid(format!(
                            "target_kind `{id}` is not declared by the game's placement policy"
                        )));
                    }
                    TargetKind::custom(id)
                }
            };
            let optional = match object.get("optional")
            {
                None | Some(serde_json::Value::Null) => false,
                Some(value) =>
                {
                    let Some(optional) = value.as_bool() else
                    {
                        return Err(invalid("`optional` must be a boolean".to_string()));
                    };
                    optional
                }
            };
            let notes = match object.get("notes")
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
            let target_root = placement.target_root(&target_kind, &plan.package_id);
            let key = (
                normalize_path(&source_root).to_ascii_lowercase(),
                normalize_path(&target_root.display().to_string()).to_ascii_lowercase(),
                target_kind.to_string(),
            );
            if !seen.insert(key)
            {
                continue;
            }
            plan.operations.push(InstallOperation {
                source_root,
                target_kind,
                target_root,
                file_count: stats.0,
                total_bytes: stats.1,
                notes,
                optional,
            });
        }
    }
    return Ok(());
}

fn source_stats(report: &PackageReport, source_root: &str) -> (usize, u64)
{
    let source = normalize_path(source_root);
    let prefix = if source == "."
    {
        String::new()
    }
    else
    {
        format!("{source}/")
    };
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    for entry in report.entries.iter().filter(|entry| return !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let matches = source == "."
            || path == source
            || path.starts_with(&prefix);
        if matches
        {
            file_count = file_count.saturating_add(1);
            total_bytes = total_bytes.saturating_add(entry.size);
        }
    }
    return (file_count, total_bytes);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

    fn report(root: &Path) -> PackageReport
    {
        return PackageReport {
            package: root.join("package"),
            game_root: root.to_path_buf(),
            kind: PackageKind::Folder,
            entries: vec![PackageEntry {
                path: "folder/data.bin".to_string(),
                size: 10,
                is_dir: false,
            }],
            readmes: Vec::new(),
            readme_documents: Vec::new(),
            readme_instructions: Vec::new(),
            readme_insights: Vec::new(),
            manifest_roots: Vec::new(),
            component_paths: BTreeSet::new(),
            install_candidates: Vec::new(),
            option_groups: Vec::new(),
            conditional_sources: Vec::new(),
            context_hints: BTreeSet::new(),
            risks: BTreeSet::new(),
            manual_payloads: Vec::new(),
            package_metadata: Vec::new(),
            shape: None,
            nested: Vec::new(),
        };
    }

    fn empty_plan(root: &Path) -> InstallPlan
    {
        return InstallPlan {
            package_id: "seventh-package".to_string(),
            package: root.join("package"),
            game_root: root.to_path_buf(),
            profile: "default".to_string(),
            operations: Vec::new(),
            skipped_options: Vec::new(),
            included_options: Vec::new(),
            warnings: Vec::new(),
            selection_warnings: Vec::new(),
        };
    }

    #[test]
    fn a_plugin_can_propose_a_validated_install_operation()
    {
        let root = test_fixture_root("propose-operations-plugin");
        fs::create_dir_all(root.join("package")).expect("create package fixture");
        let plugin = stub_plugin(
            &root.join("plugin"),
            "seventh.proposals",
            &["propose_operations"],
            r#"{"operations":[{"source_root":"folder","target_kind":"direct-managed","optional":false,"notes":["plugin proposed"]}]}"#,
        );
        let report = report(&root);
        let mut plan = empty_plan(&root);
        propose_operations_with_plugins(
            std::slice::from_ref(&plugin),
            &report.package,
            &root,
            &report,
            &mut plan,
        )
        .expect("plugin operation proposal validates");
        assert_eq!(plan.operations.len(), 1);
        let operation = plan.operations.first().expect("the proposed operation");
        assert_eq!(operation.source_root, "folder");
        assert_eq!(operation.file_count, 1);
        assert_eq!(operation.total_bytes, 10);
        assert_eq!(operation.target_root, root);
        assert_eq!(operation.notes, vec!["plugin proposed".to_string()]);
        remove_fixture_tree(&root);
    }

    /// A plugin says which files of the mod go to which declared destination.
    /// It has no way to name a path outside of either.
    #[test]
    fn a_proposal_outside_the_package_or_the_declared_destinations_is_refused()
    {
        let root = test_fixture_root("propose-operations-refused");
        fs::create_dir_all(root.join("package")).expect("create package fixture");
        let report = report(&root);
        for (case, (operation, expected)) in [
            (r#"{"source_root":"folder","target_kind":"bootstrap"}"#, "bootstrap runtime files"),
            (r#"{"source_root":"folder","target_kind":"somewhere-new"}"#, "not declared by the game's placement policy"),
            (r#"{"source_root":"folder","target_kind":"../outside"}"#, "target_kind `../outside`"),
            (r#"{"source_root":"folder","target_kind":"C:/Windows"}"#, "target_kind `C:/Windows`"),
            (r#"{"source_root":"folder"}"#, "needs a string `target_kind`"),
            (r#"{"source_root":"missing","target_kind":"direct-managed"}"#, "names no files"),
            (r#"{"source_root":"../outside","target_kind":"direct-managed"}"#, "source_root `../outside`"),
            (r#"{"source_root":"folder/../../outside","target_kind":"direct-managed"}"#, "source_root `folder/../../outside`"),
            (r#"{"source_root":"C:/Windows","target_kind":"direct-managed"}"#, "source_root `C:/Windows`"),
            (r#"{"source_root":"//server/share","target_kind":"direct-managed"}"#, "names no files"),
            (r#"{"target_kind":"direct-managed"}"#, "needs a string `source_root`"),
            (r#"{"source_root":"folder","target_kind":"direct-managed","optional":"yes"}"#, "`optional` must be a boolean"),
        ]
        .into_iter()
        .enumerate()
        {
            let plugin = stub_plugin(
                &root.join(format!("plugin-{case}")),
                "seventh.refused",
                &["propose_operations"],
                &format!(r#"{{"operations":[{operation}]}}"#),
            );
            let mut plan = empty_plan(&root);
            let refusal = propose_operations_with_plugins(
                std::slice::from_ref(&plugin),
                &report.package,
                &root,
                &report,
                &mut plan,
            )
            .expect_err(operation)
            .to_string();
            assert!(refusal.contains(expected), "{operation}: {refusal}");
            assert!(plan.operations.is_empty(), "{operation}");
        }
        remove_fixture_tree(&root);
    }
}
