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
