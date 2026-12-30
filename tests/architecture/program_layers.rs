//! The crates of the program and which of them may use which. The compiler
//! refuses a use that a manifest does not name, so the manifests are the
//! boundary, and this is the list they are held against.

use super::{is_test_file, program_files, rust_files};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// One crate of the program, and everything of this repository it may use.
struct Layer
{
    manifest: &'static str,
    may_use: &'static [&'static str],
}

/// From the lowest up. The core knows what a game is and never which games
/// exist, so no crate that names a game or a tool is in any of these lists.
const LAYERS: [Layer; 6] = [
    Layer {
        manifest: "crates/sa-mod-manager-foundation/Cargo.toml",
        may_use: &["sa-mod-manager-content-identity", "sa-mod-manager-file-system"],
    },
    Layer { manifest: "crates/sa-mod-manager-steam/Cargo.toml", may_use: &["sa-mod-manager-foundation"] },
    Layer {
        manifest: "crates/sa-mod-manager-packages/Cargo.toml",
        may_use: &[
            "sa-mod-manager-content-identity",
            "sa-mod-manager-foundation",
            "sa-mod-manager-live-memory",
            "sa-mod-manager-map-drawing",
            "sa-mod-manager-plugin-contract",
            "sa-mod-manager-plugin-host",
            "sa-mod-manager-world-scene",
            "sa-mod-manager-world-view",
        ],
    },
    Layer {
        manifest: "crates/sa-mod-manager-engine/Cargo.toml",
        may_use: &[
            "sa-mod-manager-byte-editing",
            "sa-mod-manager-byte-templates",
            "sa-mod-manager-content-identity",
            "sa-mod-manager-file-system",
            "sa-mod-manager-foundation",
            "sa-mod-manager-live-memory",
            "sa-mod-manager-machine-code",
            "sa-mod-manager-packages",
            "sa-mod-manager-plugin-contract",
            "sa-mod-manager-plugin-host",
            "sa-mod-manager-record-log",
            "sa-mod-manager-steam",
        ],
    },
    Layer {
        manifest: "crates/sa-mod-manager-desktop/Cargo.toml",
        // The last one draws any world on the graphics card and knows no game. The one before
        // it shows any map on a phone.
        may_use: &["sa-mod-manager-engine", "sa-mod-manager-logo", "sa-mod-manager-phone-map", "sa-mod-manager-world-flight"],
    },
    Layer {
        manifest: "Cargo.toml",
        may_use: &[
            "sa-mod-manager-desktop",
            "sa-mod-manager-engine",
            "sa-mod-manager-foundation",
            "sa-mod-manager-logo",
            "sa-mod-manager-packages",
        ],
    },
];

/// Libraries one crate alone may use, because its job is what they do.
const ONE_CRATES_LIBRARIES: [(&str, &str); 5] = [
    ("eframe", "sa-mod-manager-desktop"),
    ("qrcodegen", "sa-mod-manager-phone-map"),
    ("rfd", "sa-mod-manager-desktop"),
    ("ureq", "sa-mod-manager-engine"),
    ("wasmtime", "sa-mod-manager-plugin-host"),
];

fn manifest(path: &Path) -> toml::Table
{
    let text = fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    return toml::from_str(&text).unwrap_or_else(|err| panic!("parse {}: {err}", path.display()));
}

/// What the program itself is built from; `dev-dependencies` are for tests.
fn dependencies(manifest: &toml::Table) -> Vec<String>
{
    return ["dependencies", "build-dependencies"]
        .iter()
        .filter_map(|kind| return manifest.get(*kind)?.as_table())
        .flat_map(|table| return table.keys().cloned())
        .collect();
}

#[test]
fn each_crate_of_the_program_uses_only_the_layers_below_it()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut faults = Vec::new();
    for layer in &LAYERS
    {
        for used in dependencies(&manifest(&root.join(layer.manifest)))
        {
            if used.starts_with("sa-mod-manager") && !layer.may_use.contains(&used.as_str())
            {
                faults.push(format!("{} uses {used}", layer.manifest));
            }
        }
    }
    assert!(faults.is_empty(), "a game or tool belongs in a package, a front end above the engine: {faults:#?}");
}

fn crate_name(manifest: &toml::Table) -> String
{
    let name = manifest.get("package").and_then(|package| return package.get("name")).and_then(toml::Value::as_str);
    return name.expect("a crate has a name").to_string();
}

#[test]
fn no_crate_uses_the_program_and_only_its_owner_uses_a_library()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = fs::read_dir(root.join("crates")).expect("the crates folder").flatten();
    let modules = fs::read_dir(root.join("crates/package-modules")).expect("the package modules").flatten();
    let mut read = 0usize;
    let mut faults = Vec::new();
    for folder in crates.chain(modules).map(|entry| return entry.path())
    {
        let path = folder.join("Cargo.toml");
        if !path.is_file()
        {
            continue;
        }
        read = read.saturating_add(1);
        let table = manifest(&path);
        let name = crate_name(&table);
        let used = dependencies(&table);
        if used.iter().any(|dependency| return dependency == "sa-mod-manager")
        {
            faults.push(format!("{name} uses the program"));
        }
        for (library, owner) in ONE_CRATES_LIBRARIES
        {
            if name != owner && used.iter().any(|dependency| return dependency == library)
            {
                faults.push(format!("{name} uses {library}, which belongs to {owner}"));
            }
        }
    }
    assert!(read > 20, "the crates were not found: {read}");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A package's module is told what it needs and answers. Anything of the
/// program in it would tie the package to one version of the program.
#[test]
fn a_package_module_is_built_from_the_contract_and_not_from_the_program()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = ["foundation", "packages", "engine", "desktop", "plugin-host"].map(|part| return format!("sa-mod-manager-{part}"));
    let mut waiting: Vec<String> = Vec::new();
    let mut manifests: BTreeMap<String, toml::Table> = BTreeMap::new();
    for folder in ["crates", "crates/package-modules"]
    {
        for entry in fs::read_dir(root.join(folder)).expect("a folder of crates").flatten()
        {
            let path = entry.path().join("Cargo.toml");
            if !path.is_file()
            {
                continue;
            }
            let table = manifest(&path);
            let name = crate_name(&table);
            if folder.ends_with("package-modules")
            {
                waiting.push(name.clone());
            }
            manifests.insert(name, table);
        }
    }
    assert!(waiting.len() > 5, "the package modules were not found: {waiting:?}");
    let mut seen: Vec<String> = Vec::new();
    while let Some(name) = waiting.pop()
    {
        if seen.contains(&name)
        {
            continue;
        }
        assert!(!program.contains(&name), "a package module is built from {name}: {seen:?}");
        if let Some(table) = manifests.get(&name)
        {
            waiting.extend(dependencies(table).into_iter().filter(|used| return manifests.contains_key(used)));
        }
        seen.push(name);
    }
}

/// Words that name a game or its maker.
const GAME_WORDS: [&str; 16] = [
    "gta", "gta3", "gta4", "gta5", "gtasa", "gtaiv", "gtav", "grand theft auto", "san andreas", "liberty", "rockstar",
    "saints row", "sr2", "sr3", "thq", "volition",
];

/// `line` without its comment, in lower case words: `GameThing::new("a-b")`
/// reads ` game thing new a b `. A comma stays a word: `Mod, Loader` is two names, not one.
pub(super) fn words_of_code(line: &str) -> String
{
    let code = match line.find("//")
    {
        Some(0) => "",
        Some(at) if line[..at].ends_with(char::is_whitespace) => &line[..at],
        _ => line,
    };
    let mut words = String::from(" ");
    let mut was_lower = false;
    for character in code.chars()
    {
        if !character.is_alphanumeric()
        {
            words.push_str(if character == ',' { " , " } else { " " });
            was_lower = false;
            continue;
        }
        if character.is_uppercase() && was_lower
        {
            words.push(' ');
        }
        was_lower = character.is_lowercase();
        words.extend(character.to_lowercase());
    }
    return format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "));
}

/// The lines of `text` the program is built from: without the items, and the
/// module at the end, that only a test build has.
pub(super) fn lines_of_the_program(text: &str) -> Vec<(usize, &str)>
{
    let mut lines = Vec::new();
    let mut is_test_item = false;
    let mut indent = 0usize;
    for (index, line) in text.lines().enumerate()
    {
        let trimmed = line.trim_start();
        let depth = line.len().saturating_sub(trimmed.len());
        if trimmed.starts_with("#[cfg(test)]") || trimmed.starts_with("#[cfg(any(test")
        {
            is_test_item = true;
            indent = depth;
            continue;
        }
        if !is_test_item
        {
            lines.push((index.saturating_add(1), line));
            continue;
        }
        let is_end = trimmed.starts_with('}') || (trimmed.ends_with(';') && !trimmed.starts_with("#["));
        is_test_item = !(depth == indent && is_end);
    }
    return lines;
}

/// "The core should know what a game is, but never which games exist." A
/// comment may cite the game a rule was learned from; the code may not.
#[test]
fn no_code_of_the_program_names_a_game()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut faults = Vec::new();
    for (relative, path) in program_files(root)
    {
        if is_test_file(&relative)
        {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read source file");
        for (number, line) in lines_of_the_program(&text)
        {
            let words = words_of_code(line);
            if let Some(word) = GAME_WORDS.iter().find(|word| return words.contains(&format!(" {word} ")))
            {
                faults.push(format!("{relative}:{number} names `{word}`: {}", line.trim()));
            }
        }
    }
    assert!(faults.is_empty(), "what is true of one game belongs in its package: {faults:#?}");
}

#[test]
fn the_check_for_game_names_finds_one_in_code_and_not_in_a_comment()
{
    for code in ["let id = \"gta-sa\";", "SaintsRowSave::new()", "fn read_gta_v_save()", "x(\"http://a/gta\")"]
    {
        let words = words_of_code(code);
        assert!(GAME_WORDS.iter().any(|word| return words.contains(&format!(" {word} "))), "{code}: {words}");
    }
    for clean in ["// as GTA SA does", "    call(); // the Rockstar launcher", "let vantage = 1;"]
    {
        let words = words_of_code(clean);
        assert!(!GAME_WORDS.iter().any(|word| return words.contains(&format!(" {word} "))), "{clean}: {words}");
    }
    let text = "fn a()\n{\n}\n\n#[cfg(test)]\npub use x::sample;\nfn b() {}\n#[cfg(test)]\nmod tests\n{\n    fn c() {}\n}\n";
    let kept: Vec<usize> = lines_of_the_program(text).into_iter().map(|(number, _line)| return number).collect();
    assert_eq!(kept, [1, 2, 3, 4, 7]);
}

/// The program's files are found where the rules look for them: a rule over a
/// folder that moved away would pass by reading nothing.
#[test]
fn every_crate_of_the_program_is_read_by_the_rules()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = program_files(root);
    for layer in &LAYERS
    {
        let folder = layer.manifest.trim_end_matches("Cargo.toml").to_string() + "src/";
        let found = files.keys().filter(|relative| return relative.starts_with(&folder)).count();
        assert!(found > 3, "{folder} was not read: {found} files");
        assert_eq!(found, rust_files(&root.join(&folder)).len(), "{folder}");
    }
}
