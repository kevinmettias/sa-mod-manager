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
const COMPILED_ADAPTER_DISPATCH_FILES: &[&str] = &[];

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
            if is_test_only(&path) || is_cfg_test_module(&root, &path)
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
            if (production_source(&text)
                .lines()
                .any(|line| line.contains("GameAdapterId::"))
                || production_code_source(&text).contains("GameAdapterId"))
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
    let allowed_bridge: [&str; 0] = [];
    let mut pending = vec![root.clone()];
    while let Some(directory) = pending.pop()
    {
        let Ok(entries) = std::fs::read_dir(&directory) else
        {
            continue;
        };
        for entry in entries.flatten()
        {
            let path = entry.path();
            if is_test_only(&path) || is_cfg_test_module(&root, &path)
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

#[test]
fn production_source_omits_cfg_test_items_and_keeps_the_rest()
{
    let sample = "use crate::prelude::*;\n#[cfg(test)]\nuse crate::game::GameAdapterId;\n#[cfg(test)]\nimpl GameAdapterId\n{\n    fn test_only() { let text = \"}\"; }\n}\nfn production() -> Option<GameAdapterId> { None }\n";
    let production = production_source(sample);
    assert!(!production.contains("GameAdapterId::"));
    assert!(!production.contains("test_only"));
    assert!(production.contains("fn production() -> Option<GameAdapterId>"));
    assert_eq!(production.lines().count(), sample.lines().count());
}

/// Whether the parent module declares this file under `#[cfg(test)]`.
fn is_cfg_test_module(root: &std::path::Path, path: &std::path::Path) -> bool
{
    let Ok(relative) = path.strip_prefix(root) else
    {
        return false;
    };
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else
    {
        return false;
    };
    let parent_directory = relative.parent().unwrap_or_else(|| std::path::Path::new(""));
    let mut candidates = Vec::new();
    if parent_directory.as_os_str().is_empty()
    {
        candidates.push(root.join("lib.rs"));
        candidates.push(root.join("main.rs"));
    }
    else
    {
        candidates.push(root.join(parent_directory).with_extension("rs"));
        candidates.push(root.join(parent_directory).join("mod.rs"));
    }
    let declaration = format!("mod {stem};");
    for candidate in candidates
    {
        let Ok(text) = std::fs::read_to_string(candidate) else
        {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate()
        {
            let trimmed = line.trim();
            if trimmed == declaration
            {
                let previous = lines
                    .get(..index)
                    .unwrap_or(&[])
                    .iter()
                    .rev()
                    .map(|line| line.trim())
                    .find(|line| !line.is_empty() && !line.starts_with("//"));
                if previous.is_some_and(|line| line.starts_with("#[cfg(test)]"))
                {
                    return true;
                }
            }
            if trimmed == format!("#[cfg(test)] {declaration}")
            {
                return true;
            }
        }
    }
    return false;
}

/// The production source of one file, omitting items annotated
/// `#[cfg(test)]` while keeping the rest of the file (and its line numbers).
fn production_source(text: &str) -> String
{
    return scan_production(text, true);
}

/// Production code with comments and string literals removed, for scanning
/// type and identifier references that cannot hide inside comments or text.
fn production_code_source(text: &str) -> String
{
    return scan_production(text, false);
}

#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn scan_production(text: &str, keep_lexemes: bool) -> String
{
    const CFG_TEST: &str = "#[cfg(test)]";
    let chars: Vec<char> = text.chars().collect();
    let mut production = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < chars.len()
    {
        if let Some(end) = skip_lexeme(&chars, index)
        {
            if keep_lexemes
            {
                production.extend(chars[index..end].iter());
            }
            else
            {
                for character in &chars[index..end]
                {
                    if *character == '\n'
                    {
                        production.push('\n');
                    }
                }
            }
            index = end;
            continue;
        }
        let attr_end = index
            .checked_add(CFG_TEST.len())
            .filter(|end| *end <= chars.len())
            .filter(|end| {
                CFG_TEST
                    .chars()
                    .eq(chars[index..*end].iter().copied())
            });
        if let Some(attr_end) = attr_end
        {
            let end = skip_annotated_item(&chars, attr_end);
            for character in &chars[index..end]
            {
                if *character == '\n'
                {
                    production.push('\n');
                }
            }
            index = end;
            continue;
        }
        production.push(chars[index]);
        index += 1;
    }
    return production;
}

/// The index after a comment, string or character literal starting at `index`.
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn skip_lexeme(chars: &[char], index: usize) -> Option<usize>
{
    let current = *chars.get(index)?;
    let next = chars.get(index + 1).copied();
    if current == '/' && next == Some('/')
    {
        let mut end = index + 2;
        while end < chars.len() && chars[end] != '\n'
        {
            end += 1;
        }
        return Some(end);
    }
    if current == '/' && next == Some('*')
    {
        let mut depth = 1usize;
        let mut end = index + 2;
        while end < chars.len() && depth > 0
        {
            if chars[end] == '/' && chars.get(end + 1) == Some(&'*')
            {
                depth += 1;
                end += 2;
                continue;
            }
            if chars[end] == '*' && chars.get(end + 1) == Some(&'/')
            {
                depth -= 1;
                end += 2;
                continue;
            }
            end += 1;
        }
        return Some(end);
    }
    let raw_start = match (current, next)
    {
        ('r', Some('"')) => Some(index + 1),
        ('r', Some('#')) => Some(index + 1),
        ('b' | 'c', Some('r')) =>
        {
            let quote = chars.get(index + 2).copied();
            if quote == Some('"') || quote == Some('#')
            {
                Some(index + 2)
            }
            else
            {
                None
            }
        }
        _ => None,
    };
    if let Some(mut raw) = raw_start
    {
        let mut hashes = 0usize;
        while chars.get(raw) == Some(&'#')
        {
            hashes += 1;
            raw += 1;
        }
        if chars.get(raw) == Some(&'"')
        {
            raw += 1;
            while raw < chars.len()
            {
                if chars[raw] == '"'
                {
                    let mut closing = raw + 1;
                    let mut matched = 0usize;
                    while matched < hashes && chars.get(closing) == Some(&'#')
                    {
                        matched += 1;
                        closing += 1;
                    }
                    if matched == hashes
                    {
                        return Some(closing);
                    }
                }
                raw += 1;
            }
            return Some(chars.len());
        }
    }
    let string_start = if current == '"'
    {
        Some(index + 1)
    }
    else if matches!(current, 'b' | 'c') && next == Some('"')
    {
        Some(index + 2)
    }
    else
    {
        None
    };
    if let Some(mut position) = string_start
    {
        while position < chars.len()
        {
            if chars[position] == '\\'
            {
                position += 2;
                continue;
            }
            if chars[position] == '"'
            {
                return Some(position + 1);
            }
            position += 1;
        }
        return Some(chars.len());
    }
    if current == '\''
    {
        let second = chars.get(index + 1).copied()?;
        if second == '\\'
        {
            let mut position = index + 2;
            while position < chars.len() && position <= index + 12
            {
                if chars[position] == '\''
                {
                    return Some(position + 1);
                }
                position += 1;
            }
        }
        else if chars.get(index + 2) == Some(&'\'')
        {
            return Some(index + 3);
        }
    }
    return None;
}

/// Skip additional attributes, then the item the `#[cfg(test)]` attribute
/// annotates. Non-item positions (enum variants, fields, match arms) end at
/// their comma.
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn skip_annotated_item(chars: &[char], mut index: usize) -> usize
{
    loop
    {
        if let Some(end) = skip_lexeme(chars, index)
        {
            if chars.get(index) == Some(&'#')
            {
                index = end;
                continue;
            }
        }
        while chars.get(index).is_some_and(|character| character.is_whitespace())
        {
            index += 1;
        }
        if chars.get(index) == Some(&'/')
        {
            if let Some(end) = skip_lexeme(chars, index)
            {
                index = end;
                continue;
            }
        }
        if chars.get(index) == Some(&'#')
            && matches!(chars.get(index + 1), Some('[') | Some('!'))
        {
            let mut cursor = index + 1;
            if chars.get(cursor) == Some(&'!')
            {
                cursor += 1;
            }
            let mut depth = 0usize;
            while cursor < chars.len()
            {
                if let Some(end) = skip_lexeme(chars, cursor)
                {
                    cursor = end;
                    continue;
                }
                match chars[cursor]
                {
                    '[' => depth += 1,
                    ']' =>
                    {
                        depth = depth.saturating_sub(1);
                        cursor += 1;
                        if depth == 0
                        {
                            break;
                        }
                        continue;
                    }
                    _ => {}
                }
                cursor += 1;
            }
            index = cursor;
            continue;
        }
        break;
    }
    while chars.get(index).is_some_and(|character| character.is_whitespace())
    {
        index += 1;
    }
    let mut keyword_end = index;
    while chars
        .get(keyword_end)
        .is_some_and(|character| character.is_ascii_alphanumeric() || *character == '_')
    {
        keyword_end += 1;
    }
    let keyword: String = chars.get(index..keyword_end).unwrap_or(&[]).iter().collect();
    let is_use = keyword == "use";
    let is_item = matches!(
        keyword.as_str(),
        "use"
            | "pub"
            | "fn"
            | "mod"
            | "impl"
            | "struct"
            | "enum"
            | "trait"
            | "const"
            | "static"
            | "type"
            | "extern"
            | "unsafe"
            | "async"
            | "auto"
    );
    let mut cursor = keyword_end;
    let mut paren = 0usize;
    let mut bracket = 0usize;
    let mut brace = 0usize;
    while cursor < chars.len()
    {
        if let Some(end) = skip_lexeme(chars, cursor)
        {
            cursor = end;
            continue;
        }
        let character = chars[cursor];
        if is_use
        {
            match character
            {
                '(' => paren += 1,
                ')' => paren = paren.saturating_sub(1),
                '[' => bracket += 1,
                ']' => bracket = bracket.saturating_sub(1),
                '{' => brace += 1,
                '}' => brace = brace.saturating_sub(1),
                ';' if paren == 0 && bracket == 0 && brace == 0 =>
                {
                    return cursor + 1;
                }
                _ => {}
            }
            cursor += 1;
            continue;
        }
        if is_item
        {
            match character
            {
                '(' => paren += 1,
                ')' => paren = paren.saturating_sub(1),
                '[' => bracket += 1,
                ']' => bracket = bracket.saturating_sub(1),
                '{' if paren == 0 && bracket == 0 && brace == 0 =>
                {
                    return skip_balanced_block(chars, cursor);
                }
                ';' if paren == 0 && bracket == 0 =>
                {
                    return cursor + 1;
                }
                '}' if paren == 0 && bracket == 0 && brace == 0 =>
                {
                    return cursor;
                }
                _ => {}
            }
            cursor += 1;
            continue;
        }
        match character
        {
            '(' | '[' | '{' => brace += 1,
            ')' | ']' | '}' if brace == 0 => return cursor,
            ')' | ']' | '}' => brace = brace.saturating_sub(1),
            ',' | ';' if brace == 0 => return cursor + 1,
            _ => {}
        }
        cursor += 1;
    }
    return chars.len();
}

#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn skip_balanced_block(chars: &[char], open: usize) -> usize
{
    let mut depth = 0usize;
    let mut cursor = open;
    while cursor < chars.len()
    {
        if let Some(end) = skip_lexeme(chars, cursor)
        {
            cursor = end;
            continue;
        }
        match chars[cursor]
        {
            '{' => depth += 1,
            '}' =>
            {
                depth = depth.saturating_sub(1);
                cursor += 1;
                if depth == 0
                {
                    return cursor;
                }
                continue;
            }
            _ => {}
        }
        cursor += 1;
    }
    return chars.len();
}
