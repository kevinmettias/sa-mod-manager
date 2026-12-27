//! Architectural boundaries that are easy to erode and cheap to check:
//! the engine modules must not depend on the UI or CLI layers, the
//! extracted XVPE crates must not depend on the application, no two tests
//! share a fixture folder, and no module is spliced together from fragments
//! named by their position.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn files_under(root: &Path) -> Vec<PathBuf>
{
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(root)
    else
    {
        return files;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.is_dir()
        {
            files.extend(files_under(&path));
        }
        else if path.is_file()
        {
            files.push(path);
        }
    }
    return files;
}

fn rust_files(root: &Path) -> Vec<PathBuf>
{
    return files_under(root)
        .into_iter()
        .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("rs"))
        .collect();
}

fn assert_no_token(directory: &str, token: &str)
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in rust_files(&root.join(directory))
    {
        let text = fs::read_to_string(&file).expect("read source file");
        assert!(
            !text.contains(token),
            "{} references `{token}`; engine code must not depend on that layer",
            file.display()
        );
    }
}


#[test]
fn engine_modules_do_not_depend_on_the_ui()
{
    for directory in engine_modules_do_not_depend_on_the_ui_cases()
    {
        assert_no_token(directory, "crate::ui");
        assert_no_token(directory, "use eframe");
        assert_no_token(directory, "eframe::");
        assert_no_token(directory, "use egui");
        assert_no_token(directory, "egui::");
    }
}



/// Cases for `engine_modules_do_not_depend_on_the_ui`, declared apart from the logic that reads them.
fn engine_modules_do_not_depend_on_the_ui_cases() -> Vec<&'static str>
{
    return vec!["src/workspace", "src/planning", "src/parsing", "src/model"];
}
#[test]
fn engine_modules_do_not_depend_on_the_cli()
{
    for directory in engine_modules_do_not_depend_on_the_cli_cases()
    {
        assert_no_token(directory, "crate::cli");
    }
}


/// Cases for `engine_modules_do_not_depend_on_the_cli`, declared apart from the logic that reads them.
fn engine_modules_do_not_depend_on_the_cli_cases() -> Vec<&'static str>
{
    return vec!["src/workspace", "src/planning", "src/parsing", "src/model"];
}

#[test]
fn project_local_crates_do_not_depend_on_the_application()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    for name in project_local_crates_do_not_depend_on_the_application_cases()
    {
        let member = format!("crates/{name}");
        assert!(
            workspace.contains(&member),
            "{member} is not a workspace member"
        );
        let manifest = fs::read_to_string(root.join(&member).join("Cargo.toml"))
            .expect("read crate manifest");
        assert!(
            !manifest.lines().any(|line| {
                let line = line.trim_start();
                line == "sa-mod-manager"
                    || line == "[dependencies.sa-mod-manager]"
                    || line.starts_with("sa-mod-manager = ")
            }),
            "{name} must not depend on the application crate"
        );
    }
    assert!(
        !workspace.contains("sa-mod-manager-subprocess-execution"),
        "the subprocess primitive moved into src/platform/process.rs and must not remain a workspace dependency"
    );
}


/// Workspace crates the core may depend on unconditionally: generic engines and
/// primitives that name no game, tool or official codec.
const GENERIC_WORKSPACE_DEPENDENCIES: [&str; 5] = [
    "sa-mod-manager-content-identity",
    "sa-mod-manager-file-system",
    "sa-mod-manager-record-log",
    "sa-mod-manager-plugin-contract",
    "sa-mod-manager-plugin-host",
];

/// Game/tool-specific workspace crates bound to an opt-out Cargo feature. The
/// manifest itself is the boundary: a generic core build can leave every one
/// of these out, so the core source must stay compilable without them.
#[test]
fn game_specific_host_crates_are_optional_and_feature_bound()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_text = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    let manifest: toml::Table = toml::from_str(&manifest_text).expect("parse Cargo.toml");
    let dependencies = manifest
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .expect("dependencies table");
    let features = manifest
        .get("features")
        .and_then(toml::Value::as_table)
        .expect("features table");
    let default = features
        .get("default")
        .and_then(toml::Value::as_array)
        .expect("default feature list");
    let mut feature_dep_names: Vec<&str> = Vec::new();
    for (_name, value) in features
    {
        let Some(entries) = value.as_array() else
        {
            continue;
        };
        for entry in entries
        {
            if let Some(dep) = entry.as_str().and_then(|text| text.strip_prefix("dep:"))
            {
                feature_dep_names.push(dep);
            }
        }
    }
    for (crate_name, dependency) in dependencies
    {
        let path = dependency
            .get("path")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        if path != format!("crates/{crate_name}")
        {
            continue;
        }
        let optional = dependency
            .get("optional")
            .and_then(toml::Value::as_bool)
            .unwrap_or(false);
        if optional
        {
            assert!(
                feature_dep_names.contains(&crate_name.as_str()),
                "{crate_name} is optional but no feature binds `dep:{crate_name}`"
            );
        }
        else
        {
            assert!(
                GENERIC_WORKSPACE_DEPENDENCIES.contains(&crate_name.as_str()),
                "{crate_name} is a game/tool-specific workspace crate but is an unconditional dependency"
            );
        }
    }
    assert!(
        default.is_empty(),
        "default features must stay empty; package data and plugin modules own domain behavior"
    );
    for package_driven in [
        "cleo-runtime",
        "game-doctors",
        "game-support",
        "gta-sa-save",
        "special-k",
    ]
    {
        assert!(
            !default
                .iter()
                .filter_map(toml::Value::as_str)
                .any(|feature| feature == package_driven),
            "default features must not compile `{package_driven}`; package modules and data own it"
        );
    }
}

/// Compiled fallback options are explicit package manifest declarations; only
/// the bundled package that owns the implementation opts in.
#[test]
fn compiled_fallback_flags_live_in_package_manifests()
{
    const FLAGS: [&str; 6] = [
        "compiled_save_codec",
        "compiled_img_archive",
        "compiled_save_recency",
        "compiled_special_k",
        "compiled_readme_heuristic",
        "compiled_version_detector",
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let packages_root = root.join("packages");
    let mut packages: Vec<String> = fs::read_dir(&packages_root)
        .expect("read packages directory")
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().join("package.toml").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    packages.sort();
    assert!(packages.iter().any(|package| package == "gta-sa"));
    assert!(packages.iter().any(|package| package == "gta-iv"));
    for package in &packages
    {
        let path = packages_root.join(package).join("package.toml");
        let text = fs::read_to_string(path).expect("read package manifest");
        let manifest: toml::Table = toml::from_str(&text).expect("parse package manifest");
        for flag in FLAGS
        {
            assert!(
                manifest.get(flag).is_none(),
                "{package} must declare domain behavior through package plugins, not compiled fallback `{flag}`"
            );
        }
    }
}

/// Cases for `project_local_crates_do_not_depend_on_the_application`, declared apart from the logic that reads them.
fn project_local_crates_do_not_depend_on_the_application_cases() -> Vec<&'static str>
{
    return vec!["sa-mod-manager-content-identity", "sa-mod-manager-file-system", "sa-mod-manager-record-log", "sa-mod-manager-archive-plan", "sa-mod-manager-rage-package", "sa-mod-manager-gta-v-codec", "sa-mod-manager-gta-sa-codec", "sa-mod-manager-volition-codecs", "sa-mod-manager-plugin-host", "sa-mod-manager-cleo-deps", "sa-mod-manager-cleo-diagnostics", "sa-mod-manager-cleo-runtime", "sa-mod-manager-modloader-ini", "sa-mod-manager-gta-sa-version", "sa-mod-manager-gta-sa-img", "sa-mod-manager-gta-sa-save", "sa-mod-manager-gta-iv-save", "sa-mod-manager-script-logs", "sa-mod-manager-game-doctors", "sa-mod-manager-gta-sa-readme", "sa-mod-manager-special-k", "sa-mod-manager-wasm-codec-guest",];
}
#[test]
fn no_two_tests_share_a_fixture_folder_name()
{
    // A fixture folder named from the process id and the current second is
    // shared by every test that spells the same name: two of them running in
    // the same second remove each other's fixture, and one fails.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut first_use: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut shared = Vec::new();
    for file in rust_files(&root.join("src")).into_iter().chain(rust_files(&root.join("tests")))
    {
        let text = fs::read_to_string(&file).expect("read source file");
        for name in fixture_folder_names(&text)
        {
            if let Some(first) = first_use.get(&name)
            {
                shared.push(format!("`{name}` in {} and {}", first.display(), file.display()));
                continue;
            }
            first_use.insert(name, file.clone());
        }
    }
    assert!(shared.is_empty(), "fixture folder names used by more than one test: {shared:#?}");
}

/// The fixture folder names a source file formats from a process id and a
/// second alone: `"sa-mod-manager-<name>-{}-{}"`.
fn fixture_folder_names(text: &str) -> Vec<String>
{
    const OPENING: &str = "\"sa-mod-manager-";
    const PROCESS_AND_SECOND: &str = "-{}-{}";
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPENING)
    {
        // The literal starts after the opening quote and runs to the next one.
        let Some((literal, after)) = rest
            .get(start..)
            .and_then(|opening| opening.strip_prefix('"'))
            .and_then(|literal_start| literal_start.split_once('"'))
        else
        {
            break;
        };
        if literal
            .strip_suffix(PROCESS_AND_SECOND)
            .is_some_and(|name| !name.contains('{'))
        {
            names.push(literal.to_string());
        }
        rest = after;
    }
    return names;
}

/// Position N of this string is the character Windows-1252 decodes byte
/// 0x80 + N to; the five bytes it leaves undefined stay C1 controls.
const WINDOWS_1252_HIGH: &str = "\u{20ac}\u{81}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\u{2030}\u{160}\u{2039}\u{152}\u{8d}\u{17d}\u{8f}\u{90}\u{2018}\u{2019}\u{201c}\u{201d}\u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{9d}\u{17e}\u{178}";
const FIRST_HIGH_BYTE: u8 = 0x80;
const LONGEST_UTF8_SEQUENCE: usize = 4;

#[test]
fn no_source_text_is_double_encoded()
{
    // A tool that reads a source file as Windows-1252 and writes it back as
    // UTF-8 turns every em dash in a message into three characters. That
    // reached the UI again after it had been repaired, so every line is checked.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let deliberate = deliberate_double_encoded_cases();
    let mut found = Vec::new();
    for file in ["src", "tests", "crates"].into_iter().flat_map(|directory| rust_files(&root.join(directory)))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source file under the manifest")
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(&file).expect("read source file");
        for (index, line) in text.lines().enumerate()
        {
            let runs = double_encoded_runs(line);
            found.extend(
                runs.into_iter()
                    .filter(|run| {
                        !deliberate
                            .iter()
                            .any(|(module, word)| word == run && is_in_module(&relative, module))
                    })
                    .map(|run| format!("{relative}:{}: `{run}`", index + 1)),
            );
        }
    }
    assert!(found.is_empty(), "text decoded as Windows-1252 and saved again as UTF-8: {found:#?}");
}

/// Double-encoded words a comment quotes on purpose, to show the defect its code repairs.
/// Each names a module root; the word may sit in the root file or any of its submodules.
fn deliberate_double_encoded_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![
        ("src/workspace/package_repair.rs", "\u{c3}\u{a7}"),
        ("src/workspace/package_repair.rs", "\u{c3}\u{a3}"),
        ("src/workspace/display_meta.rs", "\u{c3}\u{90}"),
        ("src/workspace/display_meta.rs", "\u{c3}\u{2018}"),
        ("src/workspace/display_meta.rs", "\u{c3}\u{192}"),
    ];
}

/// Whether a source file is a module root's own file or lies in its submodule folder.
fn is_in_module(file: &str, module_root: &str) -> bool
{
    let folder = format!("{}/", module_root.trim_end_matches(".rs"));
    return file == module_root || file.starts_with(&folder);
}

/// Runs of characters that are the UTF-8 bytes of one other character read
/// back as Windows-1252: an em dash saved through the wrong decoder.
fn double_encoded_runs(line: &str) -> Vec<String>
{
    let characters: Vec<char> = line.chars().collect();
    let mut runs = Vec::new();
    for start in 0..characters.len()
    {
        let found = (2..=LONGEST_UTF8_SEQUENCE)
            .filter_map(|width| characters.get(start..)?.get(..width))
            .find(|window| narrows_to_one_character(window));
        if let Some(window) = found
        {
            runs.push(window.iter().collect());
        }
    }
    return runs;
}

fn narrows_to_one_character(window: &[char]) -> bool
{
    let bytes: Option<Vec<u8>> = window.iter().map(|character| windows_1252_byte(*character)).collect();
    return bytes
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .is_some_and(|text| text.chars().count() == 1);
}

fn windows_1252_byte(character: char) -> Option<u8>
{
    if let Ok(byte) = u8::try_from(character)
    {
        return Some(byte);
    }
    let position = WINDOWS_1252_HIGH.chars().position(|high| high == character)?;
    return u8::try_from(position).ok().and_then(|offset| FIRST_HIGH_BYTE.checked_add(offset));
}

/// Words that name a place in a sequence rather than what a file holds.
const POSITION_WORDS: [&str; 5] = ["part", "impl", "section", "chunk", "piece"];

/// Every Rust source file the crate and its tests compile from.
fn source_files(root: &Path) -> Vec<PathBuf>
{
    return ["src", "tests", "crates"]
        .into_iter()
        .flat_map(|directory| rust_files(&root.join(directory)))
        .collect();
}

#[test]
fn no_source_is_spliced_in_with_include()
{
    // The modules were once cut into fragments pasted back with include!. A
    // fragment shares its owner's namespace, so it divides nothing, and it
    // hid the owner's real size from the file-size gate. Divide a module into
    // child modules instead. The token is built in two halves so this file
    // does not match itself.
    let token = concat!("include", "!(");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut spliced = Vec::new();
    for file in source_files(root)
    {
        let text = fs::read_to_string(&file).expect("read source file");
        for (index, line) in text.lines().enumerate()
        {
            if line.contains(token)
            {
                spliced.push(format!("{}:{}", file.display(), index.saturating_add(1)));
            }
        }
    }
    assert!(spliced.is_empty(), "source spliced in with include!: {spliced:#?}");
}

/// Game, engine and developer names that capability engines must never mention.
const CAPABILITY_FORBIDDEN_TOKENS: [&str; 11] = [
    "gta",
    "grand theft auto",
    "san andreas",
    "saints row",
    "sr2",
    "sr3",
    "rage",
    "liberty",
    "rockstar",
    "thq",
    "volition",
];

/// Names of one game's loaders, which only package data and plugins hold.
const CAPABILITY_LOADER_TOKENS: [&str; 3] = ["cleo", "modloader", "mod loader"];

/// Files that still spell one: a field or value of a published package file,
/// or an example of what a package may write there.
const FILES_WITH_LOADER_TOKENS: [&str; 3] = ["adopt.rs", "compatibility.rs", "placement.rs"];

/// Lowercase text with every run of punctuation or whitespace folded to one
/// space and padded at both ends, so whole-word tokens can be matched.
fn package_adapter_id(directory: &Path) -> Option<String>
{
    let text = fs::read_to_string(directory.join("package.toml")).ok()?;
    let table: toml::Table = toml::from_str(&text).ok()?;
    return table.get("adapter").and_then(toml::Value::as_str).map(str::to_string);
}

fn normalized_words(text: &str) -> String
{
    let mut normalized = String::from(" ");
    for character in text.chars()
    {
        if character.is_alphanumeric()
        {
            for lower in character.to_lowercase()
            {
                normalized.push(lower);
            }
        }
        else if !normalized.ends_with(' ')
        {
            normalized.push(' ');
        }
    }
    normalized.push(' ');
    return normalized;
}

#[test]
fn capability_engines_name_no_game_and_reach_codecs_only_through_the_registry()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = rust_files(&root.join("src").join("capabilities"));
    let facade = root.join("src").join("capabilities.rs");
    if facade.is_file()
    {
        files.push(facade);
    }
    assert!(!files.is_empty(), "capability engine sources were not found");
    for file in files
    {
        let text = fs::read_to_string(&file).expect("read capability source");
        let normalized = normalized_words(&text);
        for token in CAPABILITY_FORBIDDEN_TOKENS
        {
            let needle = format!(" {token} ");
            assert!(
                !normalized.contains(&needle),
                "{} names `{token}`; capability engines must stay game-neutral",
                file.display()
            );
        }
        for (index, line) in text.lines().enumerate()
        {
            if line.contains("adapter_codecs") && !line.contains("CodecSet")
            {
                panic!(
                    "{}:{} reaches adapter_codecs outside the registry type",
                    file.display(),
                    index.saturating_add(1)
                );
            }
        }
    }
}

#[test]
fn capability_engines_leave_loader_names_to_packages()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("capabilities");
    for file in rust_files(&root)
    {
        let path = file.to_string_lossy().replace('\\', "/");
        let is_listed = FILES_WITH_LOADER_TOKENS.iter().any(|name| path.ends_with(&format!("/package_store/{name}")));
        if is_listed || path.contains("/tests/") || path.ends_with("/tests.rs")
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read capability source");
        let normalized = normalized_words(&text);
        for token in CAPABILITY_LOADER_TOKENS
        {
            assert!(
                !normalized.contains(&format!(" {token} ")),
                "{path} names `{token}`; a loader's name belongs in its game's package"
            );
        }
    }
}

#[test]
fn a_package_never_names_another_games_package()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let packages_root = root.join("packages");
    let entries = fs::read_dir(&packages_root).expect("packages directory exists");
    let mut package_dirs = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let Some(id) = path.file_name().and_then(|name| name.to_str()) else
        {
            continue;
        };
        package_dirs.push((id.to_string(), path));
    }
    package_dirs.sort_by(|left, right| left.0.cmp(&right.0));
    assert!(!package_dirs.is_empty(), "no adapter packages were found");
    for (id, directory) in &package_dirs
    {
        let other_ids: Vec<&str> = package_dirs
            .iter()
            .filter(|(other, _)| other != id)
            .map(|(other, _)| other.as_str())
            .collect();
        // A package's own identifier can contain another package's id as a
        // prefix (`saints-row-3-remastered` names `saints-row-3` inside its
        // own id). That is not naming the other package; mask the package's
        // own id and adapter before looking for other package ids.
        let mut own_identifiers = vec![id.clone()];
        if let Some(adapter) = package_adapter_id(directory)
        {
            own_identifiers.push(adapter);
        }
        own_identifiers.sort_by(|left, right| right.len().cmp(&left.len()));
        for file in files_under(directory)
        {
            if file.extension().and_then(|extension| extension.to_str()) == Some("wasm")
            {
                continue;
            }
            let contents = fs::read(&file).expect("read package file");
            let text = String::from_utf8_lossy(&contents);
            // `package.toml` is where a package declares its dependencies; the
            // dependency graph may name another package. Data files under a
            // game package still may not reference another game's package.
            let text = if file.file_name().and_then(|name| name.to_str()) == Some("package.toml")
            {
                text.lines()
                    .filter(|line| !line.trim_start().starts_with("depends"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            else
            {
                text.into_owned()
            };
            let mut normalized = normalized_words(&text);
            for own in &own_identifiers
            {
                let own_words = normalized_words(own);
                let own_needle = format!(" {} ", own_words.trim());
                normalized = normalized.replace(&own_needle, " ");
            }
            for other in &other_ids
            {
                let other_words = normalized_words(other);
                let needle = format!(" {} ", other_words.trim());
                assert!(
                    !normalized.contains(&needle),
                    "{} names another package `{other}`",
                    file.display()
                );
            }
        }
    }
}

/// The ids in `[[category]]` tables of a checklist, or in any list of tables.
fn text_values<'t>(table: &'t toml::Value, list: &str, key: &str) -> Vec<&'t str>
{
    let rows = table.get(list).and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default();
    return rows.iter().filter_map(|row| return row.get(key)?.as_str()).collect();
}

#[test]
fn a_map_names_only_categories_of_its_own_checklist()
{
    let packages_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let mut checked = 0usize;
    for entry in fs::read_dir(&packages_root).expect("packages directory exists").flatten()
    {
        let read = |name: &str| -> Option<toml::Value> {
            let text = fs::read_to_string(entry.path().join(name)).ok()?;
            return Some(text.parse().unwrap_or_else(|error| panic!("{}: {name}: {error}", entry.path().display())));
        };
        let (Some(map), Some(checklist)) = (read("world-map.toml"), read("progress.toml")) else
        {
            continue;
        };
        let known = text_values(&checklist, "category", "id");
        let symbols = map.get("symbols").and_then(toml::Value::as_table);
        let with_symbol = symbols.into_iter().flat_map(|table| return table.keys().map(String::as_str));
        for named in text_values(&map, "layer", "category").into_iter().chain(with_symbol)
        {
            assert!(known.contains(&named), "{}: no category `{named}`", entry.path().display());
        }
        checked = checked.saturating_add(1);
    }
    assert!(checked > 0, "no package has a map");
}

#[test]
fn no_source_path_is_named_by_its_position()
{
    // part_01.rs, impl01_02.rs, *_parts/ and sections/ said where a fragment
    // sat, not what it held. A file or folder is named for its responsibility.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut positional = Vec::new();
    for file in source_files(root)
    {
        let relative = file
            .strip_prefix(root)
            .expect("source file under the manifest")
            .to_string_lossy()
            .replace('\\', "/");
        let path = relative.trim_end_matches(".rs");
        let (folders, file_name) = path.rsplit_once('/').unwrap_or(("", path));
        let names_a_position = is_ordinal_name(file_name)
            || folders
                .split('/')
                .any(|folder| is_fragment_folder(folder) || is_ordinal_name(folder));
        if names_a_position
        {
            positional.push(relative);
        }
    }
    assert!(positional.is_empty(), "files or folders named by position: {positional:#?}");
}

/// A folder that held a module's include! fragments.
fn is_fragment_folder(name: &str) -> bool
{
    return name == "sections" || name.ends_with("_parts");
}

/// A name built from a position word and its number: `part_01`, `impl01_02`,
/// `tests_part_1`.
fn is_ordinal_name(name: &str) -> bool
{
    let words: Vec<&str> = name.split('_').collect();
    let starts_with_digit = |word: &str| word.starts_with(|character: char| character.is_ascii_digit());
    let followed_by_number = words
        .iter()
        .zip(words.iter().skip(1))
        .any(|(word, next)| POSITION_WORDS.contains(word) && starts_with_digit(next));
    let fused_with_number = words.iter().any(|word| {
        return POSITION_WORDS
            .iter()
            .any(|position| word.strip_prefix(position).is_some_and(starts_with_digit));
    });
    return followed_by_number || fused_with_number;
}

/// Every package module is the build of its own crate, from the source as it is
/// now. A copy left behind when its source changed ships old behaviour.
#[test]
fn every_package_module_is_built_from_its_source()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let installed = sa_mod_manager_module_builder::read_installed(root).expect("read the module record");
    let modules = sa_mod_manager_module_builder::package_modules(root).expect("list the package modules");
    let mut stale = Vec::new();
    for module in &modules
    {
        let source = sa_mod_manager_module_builder::source_digest(root, &module.crate_directory())
            .expect("digest the module's source");
        let Some(record) = installed.get(&module.package) else
        {
            stale.push(format!("{} was never built", module.package));
            continue;
        };
        if record.source != source
        {
            stale.push(format!("the source of {} changed since its module was built", module.package));
        }
        for file in &module.files
        {
            let digest = sa_mod_manager_module_builder::module_digest(&root.join(file))
                .expect("digest a module");
            if digest != record.module
            {
                stale.push(format!("{file} is not the module that was built for {}", module.package));
            }
        }
    }
    assert!(stale.is_empty(), "run `cargo run -p sa-mod-manager-module-builder`: {stale:?}");
}

/// A package that ships a module has its own crate for it, and a module crate
/// names no other package. One module that chose between games by plugin id is
/// what kept a new game from bringing its own code.
#[test]
fn each_package_with_a_module_has_its_own_crate()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = root.join(sa_mod_manager_module_builder::MODULE_CRATES);
    let mut packages: Vec<String> = Vec::new();
    for file in files_under(&root.join("packages"))
    {
        let is_module = file.extension().and_then(|extension| return extension.to_str()) == Some("wasm");
        let package = file
            .strip_prefix(root.join("packages"))
            .ok()
            .and_then(|path| return path.components().next())
            .map(|component| return component.as_os_str().to_string_lossy().into_owned());
        if let Some(package) = package.filter(|_| return is_module)
        {
            packages.push(package);
        }
    }
    packages.sort();
    packages.dedup();
    assert!(!packages.is_empty(), "no package ships a module");
    let mut faults = Vec::new();
    for package in &packages
    {
        let directory = crates.join(package);
        if !directory.join("Cargo.toml").is_file()
        {
            faults.push(format!("packages/{package} ships a module without a crate of its own"));
            continue;
        }
        for file in rust_files(&directory.join("src"))
        {
            let text = fs::read_to_string(&file).expect("read module source");
            for other in packages.iter().filter(|other| return *other != package)
            {
                if text.contains(&format!("\"{other}.")) || text.contains(&format!("\"{other}\""))
                {
                    faults.push(format!("{} names the package `{other}`", file.display()));
                }
            }
        }
    }
    for file in rust_files(&root.join("crates/sa-mod-manager-wasm-codec-guest/src"))
    {
        let text = fs::read_to_string(&file).expect("read library source");
        for package in packages.iter().filter(|package| return text.contains(&format!("\"{package}.")))
        {
            faults.push(format!("{} names the package `{package}`", file.display()));
        }
    }
    assert!(faults.is_empty(), "{faults:?}");
}

/// Bundled package plugin and codec manifests must declare checked-in WASM
/// modules, never host-compiled native implementations, and every checked-in
/// package module must be declared by a manifest.
#[test]
fn bundled_package_plugins_use_checked_in_wasm_modules()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let packages_root = root.join("packages");
    let mut referenced: Vec<PathBuf> = Vec::new();
    let mut package_dirs: Vec<PathBuf> = fs::read_dir(&packages_root)
        .expect("packages directory exists")
        .filter_map(|entry| return entry.ok())
        .map(|entry| return entry.path())
        .filter(|path| return path.is_dir())
        .collect();
    package_dirs.sort();
    for directory in &package_dirs
    {
        for (manifest_name, section_name) in [("plugins.toml", "plugin"), ("codecs.toml", "builtin"), ("codecs.toml", "codec")]
        {
            let manifest_path = directory.join(manifest_name);
            if !manifest_path.is_file()
            {
                continue;
            }
            let text = fs::read_to_string(&manifest_path)
                .unwrap_or_else(|err| panic!("read {}: {err}", manifest_path.display()));
            let manifest: toml::Table = toml::from_str(&text)
                .unwrap_or_else(|err| panic!("parse {}: {err}", manifest_path.display()));
            let Some(entries) = manifest.get(section_name).and_then(toml::Value::as_array) else
            {
                continue;
            };
            for entry in entries
            {
                let table = entry.as_table().expect("manifest entry is a table");
                assert!(
                    !table.contains_key("native"),
                    "{} declares a native implementation; package behavior belongs in checked-in WASM modules",
                    manifest_path.display()
                );
                let module = table
                    .get("module")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_else(|| panic!("{} entry has no module", manifest_path.display()));
                assert_eq!(
                    table.get("contract").and_then(toml::Value::as_str),
                    Some("1.0"),
                    "{} entry {} declares the host contract",
                    manifest_path.display(),
                    module
                );
                let module_path = directory.join(module);
                let bytes = fs::read(&module_path)
                    .unwrap_or_else(|err| panic!("read declared module {}: {err}", module_path.display()));
                assert!(
                    bytes.starts_with(b"\0asm"),
                    "declared module {} is not WebAssembly",
                    module_path.display()
                );
                referenced.push(fs::canonicalize(&module_path).expect("canonical module path"));
                if section_name == "plugin"
                {
                    let operations = table
                        .get("operations")
                        .and_then(toml::Value::as_array)
                        .expect("plugin entry has operations");
                    assert!(!operations.is_empty(), "plugin entry in {} has no operations", manifest_path.display());
                }
                else
                {
                    let capabilities = table
                        .get("operations")
                        .or_else(|| return table.get("capabilities"))
                        .and_then(toml::Value::as_array)
                        .expect("codec entry has operations");
                    assert!(!capabilities.is_empty(), "codec entry in {} has no operations", manifest_path.display());
                }
            }
        }
    }
    for file in files_under(&packages_root)
    {
        if file.extension().and_then(|extension| return extension.to_str()) != Some("wasm")
        {
            continue;
        }
        let canonical = fs::canonicalize(&file).expect("canonical package module path");
        assert!(
            referenced.contains(&canonical),
            "package module {} is not declared by any plugins.toml or codecs.toml",
            file.display()
        );
    }
}

/// Every strategy concern in this repo is package/plugin-extensible, so a
/// strategy enum may not silence `strategy-catalogue-has-extension` with a
/// `closed-strategy` allowance.
#[test]
fn strategy_selection_types_stay_package_extensible()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for relative in [
        "src/game_strategies",
    ]
    {
        for file in rust_files(&root.join(relative))
        {
            let text = fs::read_to_string(&file).expect("read strategy source");
            for (index, line) in text.lines().enumerate()
            {
                if line.trim_start().starts_with("//") && line.contains("closed-strategy")
                {
                    panic!(
                        "{}:{} declares a closed strategy catalogue; strategy selection types here must keep a package/plugin extension variant",
                        file.display(),
                        index.saturating_add(1)
                    );
                }
            }
        }
    }
}

/// Every declared plugin operation must be reached by production source that
/// also invokes a plugin, so the vocabulary cannot accumulate dead operations.
#[test]
fn every_plugin_operation_is_dispatched_by_production_source()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let contract = fs::read_to_string(root.join("crates/sa-mod-manager-plugin-contract/src/operations.rs"))
        .expect("read plugin operation vocabulary");
    let mut variants = Vec::new();
    let mut in_enum = false;
    for line in contract.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with("pub enum PluginOperation")
        {
            in_enum = true;
            continue;
        }
        if !in_enum
        {
            continue;
        }
        if trimmed == "}"
        {
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with("//")
        {
            continue;
        }
        let name = trimmed
            .split(|character: char| return !character.is_ascii_alphanumeric() && character != '_')
            .next()
            .unwrap_or("");
        if !name.is_empty()
        {
            variants.push(name.to_string());
        }
    }
    assert!(!variants.is_empty(), "the plugin operation enum declares no variants");
    let mut dispatched: Vec<String> = Vec::new();
    for file in rust_files(&root.join("src"))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source under repository")
            .to_string_lossy()
            .replace('\\', "/");
        if relative == "src/capabilities/plugin_operations.rs"
            || relative.ends_with("/tests.rs")
            || relative.ends_with("_tests.rs")
            || relative.contains("/tests/")
        {
            continue;
        }
        let text = match fs::read_to_string(&file)
        {
            Ok(text) => text,
            Err(_) => continue,
        };
        if !text.contains("invoke_plugin(") && !text.contains("invoke_package_plugin(")
        {
            continue;
        }
        for variant in &variants
        {
            if text.contains(&format!("PluginOperation::{variant}"))
                && !dispatched.contains(variant)
            {
                dispatched.push(variant.clone());
            }
        }
    }
    let missing: Vec<&String> = variants
        .iter()
        .filter(|variant| return !dispatched.contains(variant))
        .collect();
    assert!(
        missing.is_empty(),
        "plugin operations are declared but never passed to a production invoke_plugin call: {missing:?}"
    );
}

/// The code that decides a deployment's entry order and winners.
const DEPLOYMENT_AUTHORITY: &str = "src/planning/profile_deployment";

/// Files that compare the stored load-order numbers to list, edit, export or
/// hash the user's own order. What a run deploys comes from the authority.
const USER_ORDER_FILES: [&str; 13] = [
    "src/ui/widgets.rs",
    "src/workspace/compat/manual_steps/path_collisions.rs",
    "src/workspace/declared_dependencies/satisfy.rs",
    "src/workspace/external_order/profile_export.rs",
    "src/workspace/external_order/profile_import.rs",
    "src/workspace/integrity.rs",
    "src/workspace/membership.rs",
    "src/workspace/profile_diff/membership.rs",
    "src/workspace/profile_diff/relative_order.rs",
    "src/workspace/profiles/mod_addition.rs",
    "src/workspace/profiles/show.rs",
    "src/workspace/separators.rs",
    "src/workspace/state_report.rs",
];

/// Files that read the stored winner rules to show or check what the user wrote.
const STORED_RULE_FILES: [&str; 3] = [
    "src/ui/views/run_tab/file_winners.rs",
    "src/workspace/preflight/profile_pass.rs",
    "src/workspace/profiles/show.rs",
];

/// One authority answers which entries a profile deploys, in what order, and
/// who wins each target. Code that sorts entries or reads the stored winners
/// for itself would ignore a package's strategies, as the run and the mount
/// plan once did.
#[test]
fn only_the_deployment_authority_orders_entries_and_reads_stored_winners()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut strays = Vec::new();
    for file in rust_files(&root.join("src"))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source under repository")
            .to_string_lossy()
            .replace('\\', "/");
        let is_test = relative.contains("/tests/") || relative.ends_with("/tests.rs") || relative.ends_with("_tests.rs");
        if is_test || relative.starts_with(DEPLOYMENT_AUTHORITY)
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read source file");
        let code: String = text.chars().filter(|character| return !character.is_whitespace()).collect();
        if code.contains("load_order.cmp(") && !USER_ORDER_FILES.contains(&relative.as_str())
        {
            strays.push(format!("{relative} orders entries by `load_order`"));
        }
        let is_reading_rules = code.contains("get(\"winners\")") || code.contains("WinnerClaims::from_rules(");
        if is_reading_rules && !STORED_RULE_FILES.contains(&relative.as_str())
        {
            strays.push(format!("{relative} reads the stored winner rules"));
        }
    }
    assert!(
        strays.is_empty(),
        "resolve the deployment through `crate::planning::resolve_profile_deployment` instead: {strays:?}"
    );
}

/// The operations that change files or decide what a launch shows the game,
/// with the function each starts in.
const OPERATIONS_ON_ONE_PACKAGE_SET: [(&str, &str); 13] = [
    ("src/planning/apply.rs", "apply_install_plan_with_overrides"),
    ("src/planning/manual_edit.rs", "rewrite_game_file_journaled"),
    ("src/planning/rollback.rs", "rollback_journal_with_options"),
    ("src/planning/run/materialization.rs", "materialize_profile_for_run_preflighted_with_force"),
    ("src/planning/run/materialization.rs", "materialize_profile_for_run_inner"),
    ("src/planning/run/prepare.rs", "prepare_run"),
    ("src/workspace/preflight.rs", "preflight_profile"),
    ("src/workspace/cow/build.rs", "build_environment_with_options_and_progress"),
    ("src/workspace/cow/rebuild.rs", "rebuild_environment_with_options_and_progress"),
    ("src/workspace/cow/modloader_refresh.rs", "refresh_environment_modloader"),
    ("src/workspace/vfs_plan/profile_mounts.rs", "collect_vfs_mount_plan"),
    ("src/workspace/vfs_engine/profile_launch.rs", "launch_profile_via_vfs"),
    // Its worker threads each hold the set of the thread that starts them.
    ("src/planning/copy_journal/tree_copy.rs", "copy_files"),
];

/// The text of a function that starts at the margin, up to its closing brace.
fn function_text<'a>(source: &'a str, name: &str) -> Option<&'a str>
{
    let start = source.find(&format!("fn {name}("))?;
    let rest = source.get(start..)?;
    let end = rest.find("\n}")?;
    return rest.get(..end);
}

/// An edit to a package while an operation runs must not give its later steps
/// other rules than its first ones, so each holds the packages it began with.
#[test]
fn an_operation_that_changes_files_works_from_one_package_set()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut loose = Vec::new();
    for (path, function) in OPERATIONS_ON_ONE_PACKAGE_SET
    {
        let source = fs::read_to_string(root.join(path))
            .unwrap_or_else(|err| panic!("read {path}: {err}"))
            .replace("\r\n", "\n");
        let text = function_text(&source, function)
            .unwrap_or_else(|| panic!("{path} has no function `{function}`"));
        let holds_callers_set = text.contains("HeldOperation::of_this_thread()") && text.contains("operation.hold()");
        if !text.contains("hold_packages()") && !holds_callers_set
        {
            loose.push(format!("{path}: {function}"));
        }
    }
    assert!(loose.is_empty(), "begin these with `crate::planning::hold_packages()`: {loose:?}");
}

/// Files that load the packages for themselves: the shared snapshot, commands
/// that report on the packages, and the settings, which the snapshot needs.
const PACKAGE_LOADERS: [&str; 7] = [
    "src/capabilities/package_store/package_set.rs",
    "src/capabilities/package_store/snapshot.rs",
    "src/capabilities/raw_view.rs",
    "src/cli/games.rs",
    "src/cli/packages.rs",
    "src/cli/saves/layout.rs",
    "src/settings/resolution.rs",
];

/// Code that loads the packages for itself sees another set than the operation
/// it is part of holds.
#[test]
fn lookups_read_the_shared_package_snapshot()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut strays = Vec::new();
    for file in rust_files(&root.join("src"))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source under repository")
            .to_string_lossy()
            .replace('\\', "/");
        let is_test = relative.contains("/tests/")
            || relative.ends_with("/tests.rs")
            || relative.ends_with("_tests.rs")
            || relative.starts_with("src/test_support");
        if is_test || PACKAGE_LOADERS.contains(&relative.as_str())
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read source file").replace("\r\n", "\n");
        let mut is_test_item = false;
        for line in text.lines()
        {
            is_test_item = is_test_item || line == "#[cfg(test)]";
            if !is_test_item && line.contains("load_packages(")
            {
                strays.push(format!("{relative}: {}", line.trim()));
            }
            if line == "}"
            {
                is_test_item = false;
            }
        }
    }
    assert!(strays.is_empty(), "ask `platform_packages()` instead: {strays:?}");
}

/// Files that write what the manager itself renders, which no mod provides and
/// no package strategy places.
const GENERATED_FILE_WRITERS: [&str; 4] = [
    "src/planning/copy_journal/deployment.rs",
    "src/planning/run/modloader/managed_profile.rs",
    "src/planning/run/profile_patches.rs",
    "src/planning/run/semantic_merges.rs",
];

/// `DeploymentExecution::for_generated_files` always copies. Used for a mod's
/// files it would ignore the package's deployment strategy, as permanent
/// installs once did.
#[test]
fn only_generated_files_bypass_the_deployment_strategy()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut strays = Vec::new();
    for file in rust_files(&root.join("src"))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source under repository")
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains("/tests/")
            || relative.ends_with("/tests.rs")
            || GENERATED_FILE_WRITERS.contains(&relative.as_str())
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read source file");
        if text.contains("for_generated_files(")
        {
            strays.push(relative);
        }
    }
    assert!(strays.is_empty(), "ask the package's deployment strategy instead: {strays:?}");
}

/// The UI must never call the first-match compiled discovery helper directly:
/// ambiguous roots have to flow through ambiguity-aware `GameContext` or the
/// explicit root guard.
#[test]
fn ui_uses_ambiguity_aware_resolution_not_first_match_discovery()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in rust_files(&root.join("src/ui"))
    {
        let relative = file
            .strip_prefix(root)
            .expect("source under repository")
            .to_string_lossy()
            .replace('\\', "/");
        if relative.contains("/tests/")
            || relative.ends_with("/tests.rs")
            || relative.ends_with("_tests.rs")
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read UI source");
        assert!(
            !text.contains("discover_install_at("),
            "{} calls first-match discover_install_at directly; use ambiguity-aware GameContext or ensure_unambiguous_root",
            relative
        );
    }
}

/// Critical UI/workspace/CLI resolution entry points must keep their ambiguity
/// guard or entry markers so the nomos guard-coverage rule keeps judging them.
#[test]
fn critical_resolution_entry_points_keep_ambiguity_guards()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let requirements: [(&str, &[&str]); 8] = [
        (
            "src/game/resolution.rs",
            &[
                "// resolution-context: GameContext",
                "// resolution-outcome: GameResolution",
                "// ambiguity-guard: ensure_unambiguous_root",
                "pub(crate) fn ambiguity_error",
                "pub(crate) fn ensure_unambiguous",
            ],
        ),
        (
            "src/ui/san_andreas_mod_ui/action_status.rs",
            &[
                "// ambiguity-entry: UI action runner",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/ui/state.rs",
            &[
                "// ambiguity-entry: UI state reload",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/workspace/state.rs",
            &[
                "// ambiguity-entry: workspace state setup",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/workspace/instances.rs",
            &[
                "// ambiguity-entry: instance root resolution",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/game_launch/install_guard.rs",
            &[
                "// ambiguity-entry: supported install guard",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/cli/game_root.rs",
            &[
                "// ambiguity-guard: checked_game_root",
                "// ambiguity-guard: existing_game_root",
                "// ambiguity-entry: CLI game root arguments",
                "ensure_unambiguous_root",
            ],
        ),
        (
            "src/cli/global_options.rs",
            &[
                "// ambiguity-entry: CLI global game flag",
                "existing_game_root(",
            ],
        ),
    ];
    for (path, required) in requirements
    {
        let text = fs::read_to_string(root.join(path))
            .unwrap_or_else(|err| panic!("read {path}: {err}"));
        for needle in required
        {
            assert!(
                text.contains(needle),
                "{path} no longer contains `{needle}`; ambiguity guard coverage regressed"
            );
        }
    }
}

/// The guide is what somebody without this source code writes a package from,
/// so what it leaves out does not exist for them.
#[test]
fn the_package_guide_names_everything_a_package_can_use()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |file: &str| return fs::read_to_string(root.join(file)).unwrap_or_else(|err| panic!("read {file}: {err}"));
    let guide = read("docs/package-authors.md");
    let operations = read("crates/sa-mod-manager-plugin-contract/src/operations.rs");
    let host_calls = read("crates/sa-mod-manager-plugin-contract/src/lib.rs");
    let capability_files = read("src/capabilities/package_store/capability_files.rs");
    let mut missing: Vec<String> = Vec::new();
    let mut names = 0usize;
    let quoted = |line: &str| -> Vec<String> {
        return line.split('"').skip(1).step_by(2).map(str::to_string).collect();
    };
    let operation_ids = operations.lines().filter(|line| return line.contains("=> \"")).flat_map(quoted);
    let call_names = host_calls
        .split_once("pub mod host_files")
        .map_or("", |(_, rest)| return rest)
        .lines()
        .filter(|line| return line.trim_start().starts_with("pub const") && line.contains(": &str"))
        .filter(|line| return !line.contains("const MODULE:"))
        .flat_map(quoted);
    let files = capability_files
        .lines()
        .filter(|line| return line.trim_start().starts_with("(\""))
        .filter_map(|line| return quoted(line).into_iter().nth(1));
    for name in operation_ids.chain(call_names).chain(files)
    {
        names = names.saturating_add(1);
        if !guide.contains(&format!("`{name}`"))
        {
            missing.push(name);
        }
    }
    assert!(names > 80, "the lists were not found: {names} names");
    assert!(missing.is_empty(), "docs/package-authors.md does not name: {missing:?}");
}
