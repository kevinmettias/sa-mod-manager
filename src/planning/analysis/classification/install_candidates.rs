//! Classifies one package entry into an install candidate, with the script and mod roots it belongs to.
use crate::prelude::{CandidateRootKey, TargetStrategy};

use super::{PackageEntry, BTreeMap, InstallCandidate, EntryClassificationState, normalize_path, file_name, is_readme_name, classify_component, classify_context, classify_risk, is_documentation_path, is_uninstall_path, detect_option_group, BTreeSet, Component, detect_install_candidate_with_context};

pub(in crate::planning::analysis) const MIN_PATH_PARTS: usize = 2;

pub(in crate::planning::analysis) fn classify_package_entry(
    entry: &PackageEntry,
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    state: &mut EntryClassificationState,
    package_components: &[crate::capabilities::package_store::PackageComponentRule],
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &std::path::Path,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    uses_modloader_runtime: bool,
    game_directories: &[String],
    package_executables: &[String],
)
{
    let path = normalize_path(&entry.path);
    let lower = path.to_ascii_lowercase();
    let name = file_name(&lower);

    if !entry.is_dir && is_readme_name(name)
    {
        let readme_path = entry.path.clone();
        state.readmes.push(readme_path);
    }

    classify_component(&lower, &mut state.component_paths);
    classify_context(&lower, &mut state.context_hints);
    classify_risk(&lower, &mut state.risks, compatibility, package_executables);
    if let Some(candidate) = detect_with_plugins(plugins, game_root, &path, entry.size, entry.is_dir)
    {
        merge_install_candidate(roots, candidate);
        return;
    }
    if let Some(component) = classify_with_plugins(plugins, game_root, &path, entry.size, entry.is_dir)
    {
        let mut notes = BTreeSet::new();
        notes.insert("package-defined executable plugin component".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root: path.clone(),
                target_strategy: TargetStrategy::PACKAGE_COMPONENT.label().to_string(),
                target: TargetStrategy::PACKAGE_COMPONENT,
                package_component: Some(component),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.clone()],
            },
        );
        return;
    }
    classify_install_candidate(
        CandidateView {
            entry,
            path: &path,
            compatibility,
            uses_modloader_runtime,
            game_directories,
        },
        roots,
        state,
        package_components,
    );
}

/// Invoke package-declared `detect_install_candidate` plugin detectors before
/// the host's built-in detector chain. A response names a package component
/// and optionally a contained `source_root`; returning no `component` declines.
fn detect_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &std::path::Path,
    path: &str,
    size: u64,
    is_dir: bool,
) -> Option<InstallCandidate>
{
    for plugin in plugins
    {
        if !plugin
            .operations
            .iter()
            .any(|operation| operation == crate::capabilities::PluginOperation::DetectInstallCandidate.id())
        {
            continue;
        }
        let payload = serde_json::json!({
            "path": path,
            "size": size,
            "is_dir": is_dir,
        });
        let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::DetectInstallCandidate.id(),
            &payload,
        )
        {
            Ok(response) => response,
            Err(error) =>
            {
                crate::logging::log_warn!(
                    "detection plugin `{}` failed: {error}",
                    plugin.id
                );
                continue;
            }
        };
        let Some(component_text) = response
            .get("component")
            .and_then(serde_json::Value::as_str)
            .filter(|component| !component.trim().is_empty())
        else
        {
            continue;
        };
        let Ok(component) = crate::prelude::ComponentId::parse(component_text.trim()) else
        {
            crate::logging::log_warn!(
                "detection plugin `{}` returned invalid component `{component_text}`",
                plugin.id
            );
            continue;
        };
        let source_root = match response.get("source_root").and_then(serde_json::Value::as_str)
        {
            Some(value) =>
            {
                let normalized = normalize_path(value);
                if normalized.is_empty() || !crate::reporting::is_contained_relative_path(&normalized)
                {
                    crate::logging::log_warn!(
                        "detection plugin `{}` returned an invalid source_root `{value}`",
                        plugin.id
                    );
                    continue;
                }
                normalized
            }
            None => normalize_path(path),
        };
        let mut notes = BTreeSet::new();
        notes.insert("package-defined executable plugin detector".to_string());
        if let Some(extra) = response.get("notes").and_then(serde_json::Value::as_array)
        {
            for note in extra.iter().filter_map(serde_json::Value::as_str)
            {
                if !note.trim().is_empty()
                {
                    notes.insert(note.to_string());
                }
            }
        }
        return Some(InstallCandidate {
            source_root,
            target_strategy: TargetStrategy::PACKAGE_COMPONENT.label().to_string(),
            target: TargetStrategy::PACKAGE_COMPONENT,
            package_component: Some(component),
            file_count: 1,
            total_bytes: size,
            component_paths: BTreeSet::new(),
            notes,
            file_paths: vec![path.to_string()],
        });
    }
    return None;
}

fn classify_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &std::path::Path,
    path: &str,
    size: u64,
    is_dir: bool,
) -> Option<crate::prelude::ComponentId>
{
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ClassifyEntry)
        {
            continue;
        }
        let payload = serde_json::json!({
            "path": path,
            "size": size,
            "is_dir": is_dir,
        });
        let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ClassifyEntry.id(),
            &payload,
        )
        {
            Ok(response) => response,
            Err(error) =>
            {
                crate::logging::log_warn!(
                    "classification plugin `{}` failed: {error}",
                    plugin.id
                );
                continue;
            }
        };
        let Some(component) = response.get("component").and_then(serde_json::Value::as_str) else
        {
            continue;
        };
        match crate::prelude::ComponentId::parse(component)
        {
            Ok(id) => return Some(id),
            Err(error) =>
            {
                crate::logging::log_warn!(
                    "classification plugin `{}` returned invalid component `{component}`: {error}",
                    plugin.id
                );
            }
        }
    }
    return None;
}

/// One entry being classified, with the resolved package content context.
pub(in crate::planning::analysis) struct CandidateView<'a>
{
    pub(in crate::planning::analysis) entry: &'a PackageEntry,
    pub(in crate::planning::analysis) path: &'a str,
    pub(in crate::planning::analysis) compatibility: Option<&'a crate::capabilities::package_store::CompatibilitySpec>,
    pub(in crate::planning::analysis) uses_modloader_runtime: bool,
    pub(in crate::planning::analysis) game_directories: &'a [String],
}

pub(in crate::planning::analysis) fn classify_install_candidate(
    candidate: CandidateView<'_>,
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    state: &mut EntryClassificationState,
    package_components: &[crate::capabilities::package_store::PackageComponentRule],
)
{
    let CandidateView {
        entry,
        path,
        compatibility,
        uses_modloader_runtime,
        game_directories,
    } = candidate;
    // Example/template/docs folders carry reference material, not payload; a
    // readme root or detector must not install them.
    if is_documentation_path(path)
    {
        return;
    }
    // Uninstall content restores the game's originals; installing it would undo
    // the mod. It is reported as a removal step, never planned as a root.
    if is_uninstall_path(path)
    {
        return;
    }
    if entry.is_dir
    {
        if let Some(option) = detect_option_group(path)
        {
            state.option_roots.insert(option);
        }
        return;
    }

    let lower_for_components = path.to_ascii_lowercase();
    if let Some(rule) = package_components
        .iter()
        .find(|rule| rule.matches(&lower_for_components))
    {
        let mut notes = BTreeSet::new();
        notes.insert("package-defined content component".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root: path.to_string(),
                target_strategy: TargetStrategy::PACKAGE_COMPONENT.label().to_string(),
                target: TargetStrategy::PACKAGE_COMPONENT,
                package_component: Some(rule.id.clone()),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }

    let package_scripts_root = compatibility
        .is_some_and(|compatibility| compatibility.content.scripts_folder_root);
    // One scripts root, regardless of file type, so the whole folder lands in
    // scripts/ instead of being classified as ModLoader content; under a
    // release wrapper folder too.
    if package_scripts_root && let Some(source_root) = scripts_source_root(path)
    {
        let mut component_paths = BTreeSet::new();
        if let Some(component) = crate::parsing::component_for_role("hook-script")
        {
            component_paths.insert(component);
        }
        let mut notes = BTreeSet::new();
        notes.insert("package scripts load from the scripts/ folder".to_string());
        let Some(target) = crate::parsing::component_routing_strategy_for_role("hook-script")
            .map(|strategy| strategy.with_label("scripts folder"))
        else
        {
            return;
        };
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: target.label().to_string(),
                target,
                package_component: None,
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }
    let package_mods_root = compatibility
        .is_some_and(|compatibility| compatibility.content.mods_folder_mod_root);
    // SR2's Juiced patch loads each Mods/<mod> as one mod; keep that root so
    // a package's Mods tree is preserved, under a release wrapper folder too.
    if package_mods_root && let Some(source_root) = mods_source_root(path)
    {
        let mut notes = BTreeSet::new();
        notes.insert("package mods load from Mods/<mod>".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: TargetStrategy::MODS_FOLDER.label().to_string(),
                target: TargetStrategy::MODS_FOLDER,
                package_component: None,
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }

    if let Some(candidate) =
        detect_install_candidate_with_context(
            path,
            entry.size,
            compatibility,
            uses_modloader_runtime,
            game_directories,
        )
    {
        merge_install_candidate(roots, candidate);
        return;
    }
}

/// `[<wrapper>/]scripts` for a path inside a GTA IV/V `scripts/` folder, in
/// the package's own spelling, or `None` outside one. Only a top-level
/// `scripts/` was recognised, so a release wrapping the folder fell to the
/// wrapper fallback and installed as `<game>/<wrapper>/`, where no script hook
/// loads it. The root was also always spelled `scripts`, which names no files
/// of a package whose folder is `Scripts/`.
pub(in crate::planning::analysis) fn scripts_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let scripts = parts.iter().position(|part| part.eq_ignore_ascii_case("scripts"))?;
    return Some(parts.get(..=scripts)?.join("/"));
}

/// `[<wrapper>/]Mods/<mod>` for a path inside a Saints Row `Mods/` tree,
/// preserving case, or `None` outside one. Release archives often wrap their
/// tree in a folder named after the release; only a top-level `Mods/` was
/// recognised, so a wrapped mod was planned as loose files in the game folder
/// (SR3) or not at all (SR2).
pub(in crate::planning::analysis) fn mods_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mods = parts.iter().position(|part| part.eq_ignore_ascii_case("mods"))?;
    let end = mods.saturating_add(MIN_PATH_PARTS).min(parts.len());
    return Some(parts.get(..end)?.join("/"));
}

pub(in crate::planning::analysis) fn merge_install_candidate(
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    candidate: InstallCandidate,
)
{
    // Keyed by source *and* typed destination: two detectors can classify
    // different files inside one folder toward different places (a CLEO script
    // beside CLEO text, an ASI beside its root-level config). Collapsing those
    // by source alone loses the finer destination and strands files in the
    // wrong root. The report-facing label is not part of the key.
    let key = CandidateRootKey::for_candidate(&candidate);
    roots
        .entry(key)
        .and_modify(|existing| {
            existing.file_count = existing.file_count.saturating_add(candidate.file_count);
            existing.total_bytes = existing.total_bytes.saturating_add(candidate.total_bytes);
            let component_paths = candidate.component_paths.clone();
            existing.component_paths.extend(component_paths);
            let notes = candidate.notes.clone();
            existing.notes.extend(notes);
            existing.file_paths.extend(candidate.file_paths.iter().cloned());
        })
        .or_insert(candidate);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn package_component_rules_take_precedence_over_compiled_detection()
    {
        let rule = crate::capabilities::package_store::PackageComponentRule {
            id: crate::prelude::ComponentId::parse("seventh-asi-route").expect("component id"),
            contains: Vec::new(),
            prefixes: Vec::new(),
            suffixes: vec![".asi".to_string()],
            strategy: None,
            route: true,
            top_root: false,
            root_only: false,
            role: None,
            note: None,
        };
        let mut roots = BTreeMap::new();
        let mut state = EntryClassificationState::default();
        classify_package_entry(
            &PackageEntry {
                path: "Thing.asi".to_string(),
                size: 5,
                is_dir: false,
            },
            &mut roots,
            &mut state,
            &[rule],
            &[],
            std::path::Path::new("."),
            None,
            false,
            &[],
            &[],
        );
        let candidate = roots.values().next().expect("a classified candidate");
        assert_eq!(candidate.target_strategy, TargetStrategy::PACKAGE_COMPONENT.label());
        assert_eq!(
            candidate.package_component.as_ref().map(|id| id.as_str()),
            Some("seventh-asi-route")
        );
    }

    #[test]
    fn an_executable_classifier_plugin_claims_a_package_entry()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-classifier-plugin-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let response = r#"{"component":"seventh-mod"}"#;
        let escaped = response.replace('"', "\\\"");
        let wasm_text = format!(
            r#"(module
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped}")
                (func (export "run") (param i32 i32) (result i64)
                    (i64.const {})))"#,
            response.len()
        );
        let module_path = root.join("classifier.wasm");
        std::fs::write(
            &module_path,
            wat::parse_str(&wasm_text).expect("compile plugin module"),
        )
        .expect("write plugin module");
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: crate::prelude::CodecId::parse("seventh.classifier").expect("plugin id"),
            module: "plugins/classifier.wasm".to_string(),
            contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
            operations: vec!["classify_entry".to_string()],
            module_path,
        };
        let component =
            classify_with_plugins(&[plugin], &root, "Pack/Thing.sev", 5, false)
                .expect("the plugin classifies the entry");
        assert_eq!(component.as_str(), "seventh-mod");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_executable_detector_plugin_claims_a_package_entry()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-detector-plugin-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let response = r#"{"component":"seventh-route","source_root":"Pack/Nested","notes":["plugin detector"]}"#;
        let escaped = response.replace('"', "\\\"");
        let wasm_text = format!(
            r#"(module
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped}")
                (func (export "run") (param i32 i32) (result i64)
                    (i64.const {})))"#,
            response.len()
        );
        let module_path = root.join("detector.wasm");
        std::fs::write(
            &module_path,
            wat::parse_str(&wasm_text).expect("compile plugin module"),
        )
        .expect("write plugin module");
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: crate::prelude::CodecId::parse("seventh.detector").expect("plugin id"),
            module: "plugins/detector.wasm".to_string(),
            contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
            operations: vec!["detect_install_candidate".to_string()],
            module_path,
        };
        let candidate = detect_with_plugins(&[plugin], &root, "Pack/Nested/Thing.sev", 5, false)
            .expect("the plugin detects the entry");
        assert_eq!(candidate.source_root, "Pack/Nested");
        assert_eq!(candidate.target_strategy, TargetStrategy::PACKAGE_COMPONENT.label());
        assert_eq!(
            candidate.package_component.as_ref().map(|id| id.as_str()),
            Some("seventh-route")
        );
        assert_eq!(candidate.file_paths, vec!["Pack/Nested/Thing.sev"]);
        assert!(candidate.notes.contains("plugin detector"));
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    fn candidate(source_root: &str, target: TargetStrategy, label: &str, files: &[&str]) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: source_root.to_string(),
            target_strategy: label.to_string(),
            target,
            package_component: None,
            file_count: files.len(),
            total_bytes: files.len() as u64,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: files.iter().map(|file| file.to_string()).collect(),
        };
    }

    #[test]
    fn candidate_merging_uses_typed_destination_not_report_label()
    {
        let mut roots = BTreeMap::new();
        merge_install_candidate(
            &mut roots,
            candidate("Pack", TargetStrategy::MODS_FOLDER, "first report label", &["Pack/a.cs"]),
        );
        merge_install_candidate(
            &mut roots,
            candidate("Pack", TargetStrategy::MODS_FOLDER, "completely different label", &["Pack/b.cs"]),
        );
        assert_eq!(roots.len(), 1, "the same typed destination merges regardless of labels");
        let merged = roots.values().next().expect("merged candidate");
        assert_eq!(merged.file_count, 2);
        assert_eq!(merged.file_paths, vec!["Pack/a.cs", "Pack/b.cs"]);

        let mut separate = BTreeMap::new();
        merge_install_candidate(
            &mut separate,
            candidate("Pack", TargetStrategy::ARCHIVE_FILE, "same label", &["Pack/a.cs"]),
        );
        merge_install_candidate(
            &mut separate,
            candidate("Pack", TargetStrategy::LOOSE_CONTENT, "same label", &["Pack/b.fxt"]),
        );
        assert_eq!(separate.len(), 2, "different typed destinations stay separate with the same label");
    }
}
