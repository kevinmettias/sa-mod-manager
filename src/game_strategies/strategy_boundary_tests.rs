//! Tests that policy modules ask the adapter strategy instead of matching game ids.

/// Policy modules that run for every adapter must ask the strategy instead
/// of matching game ids. Adapter-scoped modules (the per-game doctor
/// collectors, UI wording and tests) are exempt because they are already
/// inside one game's implementation.
///
/// Each entry is a module root under `src/`; the scan covers the root file
/// and every submodule file in the folder of the same name.
const STRATEGY_CONSUMERS: &[&str] = &[
    "workspace/compat.rs",
    "workspace/preflight.rs",
    "workspace/adopt.rs",
    "workspace/bootstrap.rs",
    "workspace/load_order.rs",
    "parsing/detect.rs",
    "planning/run.rs",
    "cli.rs",
    "ui/views.rs",
    "ui/actions.rs",
];

#[test]
fn policy_modules_ask_the_adapter_instead_of_matching_game_ids()
{
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for relative in STRATEGY_CONSUMERS
    {
        let source = read_module_tree(&root.join(relative));
        let offending: Vec<&str> = source
            .lines()
            .filter(|line| line.contains("GameAdapterId::"))
            .collect();
        assert!(
            offending.is_empty(),
            "{relative} matches game ids directly; ask the GameAdapterId strategy instead: {offending:?}"
        );
    }
}

/// Production files that still carry compiled adapter dispatch. New files
/// must not reference `GameAdapterId::` variants; they must ask the adapter
/// strategy or package data instead. Entries leave this list as compiled
/// behavior moves behind package composition.
const COMPILED_ADAPTER_DISPATCH_FILES: &[&str] = &[
    "capabilities/package_store.rs",
    "game.rs",
    "game/adoption.rs",
    "game/bootstrap_checks.rs",
    "game/catalog_policy.rs",
    "game/content_guidance.rs",
    "game/discovery.rs",
    "game/foreign_content.rs",
    "game/install.rs",
    "game/online_services.rs",
    "game/package_content.rs",
    "game/resolution.rs",
    "game/runtime_logs.rs",
    "game_strategies/conflict.rs",
    "game_strategies/load_order.rs",
    "game_strategies/loader_readme_phrases.rs",
    "game_strategies/package_content.rs",
    "game_strategies/placement.rs",
    "game_strategies/readme_path.rs",
    "game_strategies/saves.rs",
    "model/identifiers.rs",
    "model/install/plan/plan_placement.rs",
    "planning/analysis/classification.rs",
    "workspace/doctor.rs",
    "workspace/doctor/gta_iv.rs",
    "workspace/doctor/gta_v.rs",
    "workspace/doctor/saints_row.rs",
    "workspace/game.rs",
    "workspace/game/infrastructure_checklist.rs",
    "workspace/game_compat/version_detection.rs",
    "workspace/rules.rs",
    "workspace/save_session/begin.rs",
    "workspace/saves_reconstruction/snapshot_candidates.rs",
    "workspace/update_check/nexus_domain.rs",
    "workspace/vortex/game_bucket.rs",
];

#[test]
fn new_production_modules_do_not_dispatch_on_compiled_game_adapters()
{
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut pending = vec![root.clone()];
    let mut offenders: Vec<String> = Vec::new();
    while let Some(directory) = pending.pop()
    {
        let Ok(entries) = std::fs::read_dir(&directory) else
        {
            continue;
        };
        for entry in entries.flatten()
        {
            let path = entry.path();
            if is_test_only(&path)
            {
                continue;
            }
            if path.is_dir()
            {
                pending.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs")
            {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else
            {
                continue;
            };
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if production_source(&text)
                .lines()
                .any(|line| line.contains("GameAdapterId::"))
                && !COMPILED_ADAPTER_DISPATCH_FILES.contains(&relative.as_str())
            {
                offenders.push(relative);
            }
        }
    }
    offenders.sort();
    assert!(
        offenders.is_empty(),
        "production files reference compiled GameAdapterId variants outside the adapter allowlist; \
         use strategy/package data or add an explicit migration entry with justification: {offenders:?}"
    );
}

/// Production code outside the adapter packages must not compare a game
/// identity to a literal string or bridge a `GameId` back to a compiled
/// adapter except in the package loader that tags packages.
#[test]
fn production_code_does_not_match_games_by_string_or_bridge_everywhere()
{
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // Game resolution is where a known game identity is matched against the
    // compiled adapter registry; the package loader tags packages the same way.
    let allowed_bridge = [
        "model/identifiers.rs",
        "capabilities/package_store.rs",
        "game/resolution.rs",
    ];
    let mut pending = vec![root];
    while let Some(directory) = pending.pop()
    {
        let Ok(entries) = std::fs::read_dir(&directory) else
        {
            continue;
        };
        for entry in entries.flatten()
        {
            let path = entry.path();
            if is_test_only(&path)
            {
                continue;
            }
            if path.is_dir()
            {
                pending.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs")
            {
                continue;
            }
            let relative = path
                .strip_prefix(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            for (index, line) in production_source(&source).lines().enumerate()
            {
                let line_number = index.saturating_add(1);
                let compares_id = [
                    "gta-sa",
                    "gta-iv",
                    "gta-v",
                    "saints-row-2",
                    "saints-row-3",
                    "saints-row-3-remastered",
                ]
                .iter()
                .any(|id| {
                    line.contains(&format!("== \"{id}\"")) || line.contains(&format!("\"{id}\" =="))
                });
                assert!(
                    !compares_id,
                    "{relative}:{line_number} compares a game id to a literal string: {line}"
                );
                if !allowed_bridge.contains(&relative.as_str())
                {
                    assert!(
                        !line.contains("known_adapter("),
                        "{relative}:{line_number} resolves a GameId through the compiled adapter bridge: {line}"
                    );
                }
            }
        }
    }
}

/// The production source of a module: its root file and every submodule
/// file beneath the folder of the same name, each read up to its first
/// `#[cfg(test)]`. Test-only files are skipped. A missing root fails the
/// test, so a moved module cannot pass by being read as empty.
fn read_module_tree(root_file: &std::path::Path) -> String
{
    let root_text = std::fs::read_to_string(root_file)
        .unwrap_or_else(|error| panic!("read policy module {}: {error}", root_file.display()));
    let mut combined = production_source(&root_text);
    let mut pending = vec![root_file.with_extension("")];
    while let Some(directory) = pending.pop()
    {
        let Ok(entries) = std::fs::read_dir(&directory)
        else
        {
            continue;
        };
        let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths
        {
            if is_test_only(&path)
            {
                continue;
            }
            if path.is_dir()
            {
                pending.push(path);
                continue;
            }
            if path.extension().is_some_and(|extension| extension == "rs")
            {
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
                combined.push_str(&production_source(&text));
            }
        }
    }
    return combined;
}

/// A file or folder that holds only tests: `tests`, `tests.rs` or `*_tests.rs`.
fn is_test_only(path: &std::path::Path) -> bool
{
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
    return stem == "tests" || stem.ends_with("_tests");
}

/// The lines of one file before its first `#[cfg(test)]`.
fn production_source(text: &str) -> String
{
    let mut production = String::new();
    for line in text.lines()
    {
        if line.trim() == "#[cfg(test)]"
        {
            break;
        }
        production.push_str(line);
        production.push('\n');
    }
    return production;
}
