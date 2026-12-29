//! Command-line argument handling, run through the real binary against temp
//! folders.

mod harness;

use std::fs;

use harness::*;

#[test]
fn game_inspects_the_folder_it_is_given()
{
    // `game [game-root]` took its first argument to check it for the
    // `version` subcommand and dropped it, so `game <folder>` inspected the
    // configured default game instead of the folder given, without a word.
    let root = temp_root("game-positional");
    let game = root.join("Game Folder");
    fs::create_dir_all(game.join("CLEO")).expect("create fixture");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let game_arg = game.display().to_string();

    let output = run(&root, &["game", &game_arg]);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&format!("game: {game_arg}")), "{stdout}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_window_hears_which_launcher_opened_it()
{
    // The window took the launcher as `--launcher`, which every command has for
    // the program that starts the game. That one was taken out first, so Play in
    // a window opened from Steam closed it instead of leaving it open.
    let root = temp_root("window-opened-by");
    let game = root.display().to_string();

    let refused = run_failing(&root, &["ui", "--game", &game, "--steam-prompt", "--opened-by", "nobody"]);

    let told = String::from_utf8_lossy(&refused.stderr);
    assert!(told.contains("--opened-by needs the id of a process"), "{told}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// What the doctor says about a game whose save folder the environment names.
fn doctor_with_a_save_folder(
    root: &std::path::Path,
    game_folder: &str,
    env: &[(&str, &str)],
) -> serde_json::Value
{
    let saves = root.join("doctor-saves");
    fs::create_dir_all(&saves).expect("create save folder");
    let saves = saves.display().to_string();
    let env = [env, &[("SA_MOD_MANAGER_SAVE_ROOT", saves.as_str())]].concat();
    let output = run_with_env(root, &["doctor", "--json", "--game", game_folder], &env);
    return serde_json::from_slice(&output.stdout).expect("parse doctor json");
}

/// The least of a Windows program that carries the mark of version 1.0 US at
/// the address where CLEO looks for it.
fn a_program_of_version_1_0_us() -> Vec<u8>
{
    const HEADER: usize = 0x80;
    const SECTIONS: usize = HEADER + 24 + 0xE0;
    const CONTENT: usize = 0x400;
    let mut bytes = vec![0u8; CONTENT + 0x1000];
    let mut put = |at: usize, value: &[u8]| {
        let part = bytes.get_mut(at..at.saturating_add(value.len())).expect("a place in the program");
        part.copy_from_slice(value);
    };
    put(0, b"MZ");
    put(0x3C, &(HEADER as u32).to_le_bytes());
    put(HEADER, b"PE\0\0");
    put(HEADER + 6, &1u16.to_le_bytes());
    put(HEADER + 20, &0xE0u16.to_le_bytes());
    put(HEADER + 24 + 28, &0x40_0000u32.to_le_bytes());
    put(SECTIONS + 8, &0x1000u32.to_le_bytes());
    put(SECTIONS + 12, &0x4A_4000u32.to_le_bytes());
    put(SECTIONS + 20, &(CONTENT as u32).to_le_bytes());
    put(CONTENT + 4, &0x83_39CAu32.to_le_bytes());
    return bytes;
}

#[test]
fn doctor_knows_a_san_andreas_program_of_version_1_0_us()
{
    // The package's module read the program past its host, which always fails,
    // and doctor called every good 1.0 US program unfit for CLEO.
    let root = temp_root("doctor-exe-version");
    let game = root.join("San Andreas");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("gta_sa.exe"), a_program_of_version_1_0_us()).expect("write program");

    // The bare folder lacks its loaders, so doctor itself ends with an error.
    let output = run_failing(&root, &["doctor", "--json", "--game", &game.display().to_string()]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse doctor json");

    let findings = report.get("findings").and_then(serde_json::Value::as_array).expect("doctor findings");
    let version = findings
        .iter()
        .find(|finding| finding["id"] == "bootstrap.exe_version")
        .unwrap_or_else(|| panic!("no finding about the version: {report}"));
    assert_eq!(version["severity"], "info", "{version}");
    assert!(version["title"].as_str().unwrap_or_default().contains("1.0 US"), "{version}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_external_package_game_is_discovered_and_placed_by_its_package()
{
    let root = temp_root("external-game-package");
    let game = root.join("SeventhGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write game executable");
    fs::write(game.join("SeventhProxy.dll"), b"dll").expect("write loader proxy");
    let packages = root.join("packages");
    let package = packages.join("seventh-game");
    let shared_package = packages.join("seventh-shared");
    fs::create_dir_all(&package).expect("create package folder");
    fs::create_dir_all(&shared_package).expect("create shared package folder");
    fs::write(
        shared_package.join("package.toml"),
        "id = \"seventh-shared\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-shared\"\ncapabilities = [\"compatibility\", \"hazards\"]\ndepends = []\n",
    )
    .expect("write shared package manifest");
    fs::write(
        shared_package.join("compatibility.toml"),
        "[[manual_payload]]\nextensions = [\"sv7shared\"]\ntool = \"SharedTool\"\nreason = \"shared payload must be unpacked by SharedTool\"\n",
    )
    .expect("write shared compatibility rules");
    fs::write(
        shared_package.join("hazards.toml"),
        "[[rule]]\nid = \"shared-loader-marker\"\nkind = \"folder-requires-patch\"\nprefix = \"plugins/\"\nmarker_files = [\"SeventhLoader.dat\"]\nmessage = \"this profile deploys {count} file(s) under plugins/ but SeventhLoader.dat is missing\"\n",
    )
    .expect("write shared hazard rules");
    fs::write(
        package.join("package.toml"),
        "id = \"seventh-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-seventh-game\"\ncapabilities = [\"game\", \"readme\", \"compatibility\", \"hazards\", \"deployment\", \"conflicts\", \"launch\", \"discovery\", \"placement\", \"components\", \"variants\", \"bootstrap\", \"saves\", \"save-layout\", \"diagnostics\", \"codecs\", \"plugins\", \"load-order\", \"adopt\"]\ndepends = [\"seventh-shared >= 0.1.0\"]\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("game.toml"),
        "[game]\nname = \"The Seventh Game\"\n\n[integrations]\nnexus = \"seventhgame\"\nvortex = \"seventhgame\"\n",
    )
    .expect("write game metadata");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Seventh.exe\"]\nloaders = [\"SeventhProxy.dll\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("placement.toml"),
        "strategy = \"destination-map\"\n[destinations]\n\"direct-managed\" = \"mods/{package}\"\n\"seventh-mod\" = \"custom/{package}\"\n\"specialdest\" = \"readme-routed/{package}\"\n\"asi\" = \"plugins\"\n",
    )
    .expect("write placement spec");
    fs::write(
        package.join("components.toml"),
        "[[component]]\nid = \"seventh-mod\"\nsuffixes = [\".sev\"]\n",
    )
    .expect("write components spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"seventh-classic\"\ndisplay_name = \"Seventh Classic\"\nexecutables = [\"Seventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("bootstrap.toml"),
        "strategy = \"verification-rules\"\n[[check]]\nid = \"seventh-proxy\"\nlabel = \"Seventh proxy loader\"\npath = \"SeventhProxy.dll\"\nrequired = true\n",
    )
    .expect("write bootstrap spec");
    fs::write(
        package.join("saves.toml"),
        "[saves]\nstrategy = \"rule-scan\"\nsuffixes = [\".sv7\"]\nsnapshot_extra_files = [\"profile.dat\"]\nsnapshot_exclude_files = [\"seventh_old.sv7\"]\nsnapshot_exclude_patterns = [\"seventh_bak*\"]\n",
    )
    .expect("write saves spec");
    fs::write(
        package.join("diagnostics.toml"),
        "[[check]]\nid = \"seventh-proxy\"\nlabel = \"Seventh proxy loader\"\npath = \"SeventhProxy.dll\"\nrequired = true\n\n[[log]]\nid = \"loader-error\"\nlabel = \"Seventh loader reported an error\"\npath = \"Seventh.log\"\ncontains = \"failed to load\"\nseverity = \"info\"\n",
    )
    .expect("write diagnostics spec");
    fs::create_dir_all(package.join("codecs")).expect("create codec folder");
    let codec_response = r#"{"bytes_hex":"68656c6c6f"}"#;
    let codec_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        codec_response.replace('"', "\\\""),
        codec_response.len()
    );
    fs::write(
        package.join("codecs").join("seventh-save.wasm"),
        wat::parse_str(&codec_wat).expect("compile codec module"),
    )
    .expect("write codec module");
    // Use a bundled compiled builtin id so the binary proves a package-declared
    // external module overrides the compiled implementation.
    fs::write(
        package.join("codecs.toml"),
        "[[codec]]\nid = \"gta-v.save\"\nmodule = \"codecs/seventh-save.wasm\"\ncontract = \"1.0\"\noperations = [\"decrypt_save\"]\n",
    )
    .expect("write codecs spec");
    fs::write(
        package.join("save-layout.toml"),
        "[[format]]\nid = \"seventh-save\"\nmatch = { name_glob = \"seventh_*.sv7\" }\ndecode = \"gta-v.save\"\nendian = \"little\"\n\n[[format.field]]\npath = \"body.magic\"\nat = 0x0\ntype = \"ascii\"\nlength = 5\n",
    )
    .expect("write save-layout spec");
    let unsafe_package = packages.join("seventh-unsafe");
    fs::create_dir_all(unsafe_package.join("codecs")).expect("create unsafe codec package");
    fs::write(
        unsafe_package.join("package.toml"),
        "id = \"seventh-unsafe\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-unsafe\"\ncapabilities = [\"codecs\", \"save-layout\"]\ndepends = []\n",
    )
    .expect("write unsafe package manifest");
    let unsafe_wat = r#"(module
        (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (global $next (mut i32) (i32.const 4096))
        (func (export "alloc") (param $len i32) (result i32)
            (local $ptr i32)
            (local.set $ptr (global.get $next))
            (global.set $next (i32.add (local.get $ptr) (local.get $len)))
            (local.get $ptr))
        (data (i32.const 256) "../outside.txt")
        (func (export "run") (param i32 i32) (result i64)
            (if (i32.lt_s
                    (call $read_file (i32.const 256) (i32.const 14) (i32.const 512) (i32.const 16))
                    (i32.const 0))
                (then (unreachable)))
            (i64.const 0)))"#;
    fs::write(
        unsafe_package.join("codecs").join("unsafe.wasm"),
        wat::parse_str(unsafe_wat).expect("compile unsafe codec module"),
    )
    .expect("write unsafe codec module");
    fs::write(
        unsafe_package.join("codecs.toml"),
        "[[codec]]\nid = \"seventh.unsafe\"\nmodule = \"codecs/unsafe.wasm\"\ncontract = \"1.0\"\noperations = [\"decrypt_save\"]\n",
    )
    .expect("write unsafe codecs spec");
    fs::write(
        unsafe_package.join("save-layout.toml"),
        "[[format]]\nid = \"unsafe\"\nmatch = { name_glob = \"unsafe_*.sv7\" }\ndecode = \"seventh.unsafe\"\nendian = \"little\"\n\n[[format.field]]\npath = \"body.magic\"\nat = 0x0\ntype = \"ascii\"\nlength = 5\n",
    )
    .expect("write unsafe save-layout spec");
    let future_package = packages.join("seventh-future");
    fs::create_dir_all(future_package.join("codecs")).expect("create future codec package");
    fs::write(
        future_package.join("package.toml"),
        "id = \"seventh-future\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-future\"\ncapabilities = [\"codecs\"]\ndepends = []\n",
    )
    .expect("write future package manifest");
    fs::write(future_package.join("codecs").join("future.wasm"), b"\0asm\x01\0\0\0")
        .expect("write future codec module");
    fs::write(
        future_package.join("codecs.toml"),
        "[[codec]]\nid = \"seventh.future\"\nmodule = \"codecs/future.wasm\"\ncontract = \"2.0\"\noperations = [\"decrypt_save\"]\n",
    )
    .expect("write future codecs spec");
    let future_plugin_package = packages.join("seventh-future-plugin");
    fs::create_dir_all(future_plugin_package.join("plugins")).expect("create future plugin package");
    fs::write(
        future_plugin_package.join("package.toml"),
        "id = \"seventh-future-plugin\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-future-plugin\"\ncapabilities = [\"plugins\"]\ndepends = []\n",
    )
    .expect("write future plugin package manifest");
    fs::write(
        future_plugin_package.join("plugins").join("future.wasm"),
        b"\0asm\x01\0\0\0",
    )
    .expect("write future plugin module");
    fs::write(
        future_plugin_package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.future\"\nmodule = \"plugins/future.wasm\"\ncontract = \"2.0\"\noperations = [\"validate_proposal\"]\n",
    )
    .expect("write future plugin spec");
    let invalid_package = packages.join("seventh-invalid");
    fs::create_dir_all(invalid_package.join("codecs")).expect("create invalid codec package");
    fs::write(
        invalid_package.join("package.toml"),
        "id = \"seventh-invalid\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-invalid\"\ncapabilities = [\"codecs\", \"save-layout\"]\ndepends = []\n",
    )
    .expect("write invalid package manifest");
    let invalid_response = r#"{"bytes_hex":"zz"}"#;
    let invalid_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        invalid_response.replace('"', "\\\""),
        invalid_response.len()
    );
    fs::write(
        invalid_package.join("codecs").join("invalid.wasm"),
        wat::parse_str(&invalid_wat).expect("compile invalid codec module"),
    )
    .expect("write invalid codec module");
    fs::write(
        invalid_package.join("codecs.toml"),
        "[[codec]]\nid = \"seventh.invalid\"\nmodule = \"codecs/invalid.wasm\"\ncontract = \"1.0\"\noperations = [\"decrypt_save\"]\n",
    )
    .expect("write invalid codecs spec");
    fs::write(
        invalid_package.join("save-layout.toml"),
        "[[format]]\nid = \"invalid\"\nmatch = { name_glob = \"invalid_*.sv7\" }\ndecode = \"seventh.invalid\"\nendian = \"little\"\n\n[[format.field]]\npath = \"body.magic\"\nat = 0x0\ntype = \"ascii\"\nlength = 5\n",
    )
    .expect("write invalid save-layout spec");
    fs::create_dir_all(package.join("plugins")).expect("create plugin folder");
    let plugin_response = r#"{"accepted":false,"reason":"policy violation"}"#;
    let plugin_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        plugin_response.replace('"', "\\\""),
        plugin_response.len()
    );
    fs::write(
        package.join("plugins").join("validator.wasm"),
        wat::parse_str(&plugin_wat).expect("compile plugin module"),
    )
    .expect("write plugin module");
    let conflict_response = r#"{"warnings":["seventh plugin conflict warning"]}"#;
    let conflict_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        conflict_response.replace('"', "\\\""),
        conflict_response.len()
    );
    fs::write(
        package.join("plugins").join("conflicts.wasm"),
        wat::parse_str(&conflict_wat).expect("compile conflict plugin module"),
    )
    .expect("write conflict plugin module");
    let transform_response = r#"{"bytes_hex":null}"#;
    let transform_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        transform_response.replace('"', "\\\""),
        transform_response.len()
    );
    fs::write(
        package.join("plugins").join("transform.wasm"),
        wat::parse_str(&transform_wat).expect("compile transform plugin module"),
    )
    .expect("write transform plugin module");
    let restore_response = r#"{"accepted":true,"reason":"ok"}"#;
    let restore_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        restore_response.replace('"', "\\\""),
        restore_response.len()
    );
    fs::write(
        package.join("plugins").join("restore.wasm"),
        wat::parse_str(&restore_wat).expect("compile restore plugin module"),
    )
    .expect("write restore plugin module");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.validator\"\nmodule = \"plugins/validator.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_proposal\"]\n\n[[plugin]]\nid = \"seventh.conflicts\"\nmodule = \"plugins/conflicts.wasm\"\ncontract = \"1.0\"\noperations = [\"analyze_conflict\"]\n\n[[plugin]]\nid = \"seventh.archive\"\nmodule = \"plugins/transform.wasm\"\ncontract = \"1.0\"\noperations = [\"transform_archive_entry\"]\n\n[[plugin]]\nid = \"seventh.restore\"\nmodule = \"plugins/restore.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_save_restore\"]\n",
    )
    .expect("write plugin spec");
    fs::write(package.join("load-order.toml"), "[load_order]\nstrategy = \"alphabetical\"\n")
        .expect("write load-order spec");
    fs::write(
        package.join("adopt.toml"),
        "[adopt]\nfolders = [\"plugins\"]\n\n[[adopt.bootstrap]]\nlabel = \"Seventh proxy loader\"\npath = \"SeventhProxy.dll\"\n",
    )
    .expect("write adopt spec");
    fs::write(
        package.join("readme.toml"),
        "[loader]\nnames = [\"seventh loader\"]\nveto_phrases = [\"not compatible with seventh loader\"]\nfree_phrases = [\"without seventh loader\"]\n",
    )
    .expect("write readme vocabulary");
    fs::write(
        package.join("compatibility.toml"),
        "[[manual_payload]]\nextensions = [\"sv7lib\"]\ntool = \"SeventhTool\"\nreason = \"library payload must be unpacked by SeventhTool\"\n",
    )
    .expect("write compatibility rules");
    fs::write(
        package.join("hazards.toml"),
        "[[rule]]\nid = \"seventh-asi-loader\"\nkind = \"missing-loader\"\nsuffix = \".asi\"\nloaders = [\"SeventhProxy.dll\"]\nmessage = \"this profile deploys {count} .asi file(s) but SeventhProxy.dll is missing\"\n",
    )
    .expect("write hazard rules");
    fs::write(
        package.join("deployment.toml"),
        "[deployment]\nstrategy = \"copy\"\n",
    )
    .expect("write deployment policy");
    fs::write(
        package.join("conflicts.toml"),
        "[conflicts]\nstrategy = \"path\"\n",
    )
    .expect("write conflicts policy");
    fs::write(
        package.join("launch.toml"),
        "[launch]\nstrategy = \"exe\"\ndirect_programs = [\"Seventh.exe\"]\n",
    )
    .expect("write launch policy");
    fs::write(game.join("Seventh.log"), "loader: failed to load plugin\n").expect("write log fixture");
    let bundled_packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let package_roots = std::env::join_paths([packages.clone(), bundled_packages])
        .expect("join package roots");
    let packages_arg = package_roots.to_string_lossy().into_owned();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let output = run_with_env(
        &root,
        &["games", "--roots", &root.display().to_string(), "--json"],
        &env,
    );
    let listing: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse games json");
    let entries = listing.as_array().expect("games array");
    let external = entries
        .iter()
        .find(|entry| entry.pointer("/adapter").and_then(serde_json::Value::as_str) == Some("the-seventh-game"))
        .expect("the added game is listed like any other");
    assert_eq!(
        external.pointer("/display_name").and_then(serde_json::Value::as_str),
        Some("The Seventh Game"),
        "the package game metadata supplies the display name"
    );
    assert_eq!(external.pointer("/executable").and_then(serde_json::Value::as_str), Some("Seventh.exe"));
    assert_eq!(
        external.pointer("/variants/0/id").and_then(serde_json::Value::as_str),
        Some("seventh-classic")
    );
    assert_eq!(
        external.pointer("/variants/0/executables/0").and_then(serde_json::Value::as_str),
        Some("Seventh.exe")
    );
    for (field, expected) in [
        ("/variants/0/strategies/placement", "destination-map"),
        ("/variants/0/strategies/deployment", "copy"),
        ("/variants/0/strategies/load_order", "alphabetical"),
        ("/variants/0/strategies/conflict", "path"),
        ("/variants/0/strategies/launch", "exe"),
        ("/variants/0/strategies/saves", "rule-scan"),
        ("/variants/0/strategies/bootstrap", "verification-rules"),
    ]
    {
        assert_eq!(
            external.pointer(field).and_then(serde_json::Value::as_str),
            Some(expected),
            "the external package reports the strategy its policy file executes: {field} in {external}"
        );
    }
    let packages_output = run_with_env(&root, &["packages", "--json"], &env);
    let packages_listing: serde_json::Value =
        serde_json::from_slice(&packages_output.stdout).expect("parse packages json");
    let packages_array = packages_listing.as_array().expect("packages array");
    let shared_entry = packages_array
        .iter()
        .find(|entry| entry.pointer("/id").and_then(serde_json::Value::as_str) == Some("seventh-shared"))
        .expect("the shared dependency package is listed");
    assert_eq!(
        shared_entry.pointer("/shared").and_then(serde_json::Value::as_bool),
        Some(true),
        "shared package identity is visible: {shared_entry}"
    );
    let game_entry = packages_array
        .iter()
        .find(|entry| entry.pointer("/id").and_then(serde_json::Value::as_str) == Some("seventh-game"))
        .expect("the external game package is listed");
    assert_eq!(
        game_entry.pointer("/shared").and_then(serde_json::Value::as_bool),
        Some(false)
    );
    assert_eq!(
        game_entry.pointer("/depends/0").and_then(serde_json::Value::as_str),
        Some("seventh-shared >= 0.1.0"),
        "package dependencies are visible with their version range: {game_entry}"
    );
    let future_entry = packages_array
        .iter()
        .find(|entry| entry.pointer("/id").and_then(serde_json::Value::as_str) == Some("seventh-future"))
        .expect("the incompatible-contract package is listed");
    assert_eq!(
        future_entry.pointer("/status").and_then(serde_json::Value::as_str),
        Some("rejected"),
        "an incompatible codec contract is rejected by package loading: {future_entry}"
    );
    assert!(
        future_entry
            .pointer("/reason")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|reason| reason.contains("contract") && reason.contains("not supported")),
        "the rejection names the unsupported codec contract: {future_entry}"
    );
    let future_plugin_entry = packages_array
        .iter()
        .find(|entry| {
            entry.pointer("/id").and_then(serde_json::Value::as_str)
                == Some("seventh-future-plugin")
        })
        .expect("the incompatible plugin-contract package is listed");
    assert_eq!(
        future_plugin_entry.pointer("/status").and_then(serde_json::Value::as_str),
        Some("rejected"),
        "an incompatible plugin contract is rejected by package loading: {future_plugin_entry}"
    );
    assert!(
        future_plugin_entry
            .pointer("/reason")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|reason| reason.contains("plugin") && reason.contains("2.0")),
        "the rejection names the unsupported plugin contract: {future_plugin_entry}"
    );
    let bootstrap = run_with_env(
        &root,
        &["bootstrap", "verify", "--game", &game.display().to_string(), "--json"],
        &env,
    );
    let report: serde_json::Value = serde_json::from_slice(&bootstrap.stdout).expect("parse bootstrap json");
    assert_eq!(
        report.pointer("/checks/0/id").and_then(serde_json::Value::as_str),
        Some("seventh-proxy")
    );
    assert_eq!(report.pointer("/checks/0/ok").and_then(serde_json::Value::as_bool), Some(true));
    let game_folder = game.display().to_string();
    let unlocated = run_failing_with_env(&root, &["doctor", "--json", "--game", &game_folder], &env);
    assert!(
        String::from_utf8_lossy(&unlocated.stdout).contains("saves.unresolved"),
        "a package that declares saves and names no folder for them gets a warning"
    );
    let doctor = doctor_with_a_save_folder(&root, &game_folder, &env);
    let engine_findings = doctor
        .pointer("/findings")
        .and_then(serde_json::Value::as_array)
        .expect("doctor findings");
    assert!(
        engine_findings.iter().any(|finding| {
            finding.pointer("/id").and_then(serde_json::Value::as_str) == Some("package.seventh-proxy")
                && finding.pointer("/severity").and_then(serde_json::Value::as_str) == Some("info")
        }),
        "the package diagnostic check is reported by doctor: {doctor}"
    );
    assert!(
        engine_findings.iter().any(|finding| {
            finding.pointer("/id").and_then(serde_json::Value::as_str) == Some("package.log.loader-error")
                && finding.pointer("/severity").and_then(serde_json::Value::as_str) == Some("info")
        }),
        "the package log rule is reported by doctor: {doctor}"
    );

    // A variant the package does not declare is refused before anything is
    // copied, naming the variants the package does declare.
    run_with_env(
        &root,
        &[
            "profile-variant",
            "default",
            "missing-variant",
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let refused = run_failing_with_env(
        &root,
        &[
            "prepare-run",
            "default",
            "--launch",
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let refused_text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        refused_text.contains("seventh-classic"),
        "the refusal lists the package variants: {refused_text}"
    );
    run_with_env(
        &root,
        &[
            "profile-variant",
            "default",
            "none",
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );

    // Content placed by the package's destination map lands in its folder.
    let game_arg = game.display().to_string();
    let inspected = run_with_env(&root, &["game", &game_arg], &env);
    let inspected_text = String::from_utf8_lossy(&inspected.stdout);
    assert!(
        inspected_text.contains("The Seventh Game [the-seventh-game]")
            && inspected_text.contains("seventh-classic"),
        "game inspection describes the external package game: {inspected_text}"
    );
    let version = run_with_env(
        &root,
        &["game", "version", "--game", &game_arg, "--json"],
        &env,
    );
    let version: serde_json::Value =
        serde_json::from_slice(&version.stdout).expect("parse game version json");
    assert_eq!(
        version.pointer("/info/adapter").and_then(serde_json::Value::as_str),
        Some("the-seventh-game"),
        "{version}"
    );
    assert_eq!(
        version.pointer("/info/variant").and_then(serde_json::Value::as_str),
        Some("seventh-classic"),
        "{version}"
    );
    assert_eq!(
        version.pointer("/info/display").and_then(serde_json::Value::as_str),
        Some("Seventh Classic"),
        "{version}"
    );
    // Registering the external install lets later commands select it by its
    // package game metadata display name.
    let registered = run_with_env(
        &root,
        &["games", "--roots", &root.display().to_string(), "--register"],
        &env,
    );
    let registered_text = String::from_utf8_lossy(&registered.stdout);
    assert!(
        registered_text.contains("registered 1 installs"),
        "the external install is registered: {registered_text}"
    );
    let by_name = run_with_env(
        &root,
        &["game", "--install", "The Seventh Game"],
        &env,
    );
    assert!(
        String::from_utf8_lossy(&by_name.stdout).contains("The Seventh Game [the-seventh-game]"),
        "a registered external game resolves by display name"
    );
    run_with_env(&root, &["init", "--game", &game_arg], &env);
    let bundle_path = root.join("seventh-profile.json");
    run_with_env(
        &root,
        &[
            "profile-export",
            "default",
            "--output",
            &bundle_path.display().to_string(),
            "--game",
            &game_arg,
        ],
        &env,
    );
    let bundle: serde_json::Value =
        serde_json::from_slice(&fs::read(&bundle_path).expect("read profile bundle"))
            .expect("parse profile bundle");
    assert_eq!(
        bundle.pointer("/game").and_then(serde_json::Value::as_str),
        Some("the-seventh-game"),
        "a profile bundle records the external package game id: {bundle}"
    );
    run_with_env(
        &root,
        &[
            "profile-import",
            &bundle_path.display().to_string(),
            "--name",
            "seventh-copy",
            "--game",
            &game_arg,
        ],
        &env,
    );
    assert!(
        game.join(".sa-mod-manager")
            .join("profiles")
            .join("seventh-copy.json")
            .is_file(),
        "the external game's own bundle imports into itself"
    );
    let other_game = root.join("OtherGame");
    fs::create_dir_all(&other_game).expect("create other game folder");
    fs::write(other_game.join("gta_sa.exe"), b"exe").expect("write other game executable");
    let refused = run_failing_with_env(
        &root,
        &[
            "profile-import",
            &bundle_path.display().to_string(),
            "--name",
            "other",
            "--game",
            &other_game.display().to_string(),
        ],
        &env,
    );
    let refused_text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        refused_text.contains("The Seventh Game") && refused_text.contains("GTA San Andreas"),
        "the external game's bundle is refused by another game: {refused_text}"
    );
    fs::remove_dir_all(&other_game).expect("remove other game folder");
    let doctor = doctor_with_a_save_folder(&root, &game_arg, &env);
    let active_findings = doctor
        .pointer("/findings")
        .and_then(serde_json::Value::as_array)
        .expect("doctor findings");
    assert!(
        !active_findings.iter().any(|finding| {
            finding.pointer("/id").and_then(serde_json::Value::as_str) == Some("launch.target")
        }),
        "doctor resolves the external package's launch target: {doctor}"
    );
    let gate = run_with_env(
        &root,
        &["report", "gate", "default", "--json", "--game", &game_arg],
        &env,
    );
    let gate: serde_json::Value = serde_json::from_slice(&gate.stdout).expect("parse gate json");
    assert_eq!(
        gate.pointer("/adapter").and_then(serde_json::Value::as_str),
        Some("the-seventh-game"),
        "the completion gate names the external package game: {gate}"
    );
    for subcommand in ["state", "provenance"]
    {
        let report_output = run_with_env(
            &root,
            &["report", subcommand, "--json", "--game", &game_arg],
            &env,
        );
        let report: serde_json::Value =
            serde_json::from_slice(&report_output.stdout).expect("parse report json");
        assert_eq!(
            report.pointer("/adapter").and_then(serde_json::Value::as_str),
            Some("the-seventh-game"),
            "report {subcommand} names the external package game: {report}"
        );
    }
    let save_root = root.join("saves");
    fs::create_dir_all(&save_root).expect("create save folder");
    fs::write(save_root.join("seventh_01.sv7"), b"save").expect("write save fixture");
    fs::write(save_root.join("seventh_old.sv7"), b"old").expect("write excluded save fixture");
    fs::write(save_root.join("seventh_bak_01.sv7"), b"bak").expect("write excluded pattern fixture");
    fs::write(save_root.join("profile.dat"), b"profile").expect("write profile fixture");
    fs::write(save_root.join("notes.txt"), b"notes").expect("write non-save fixture");
    let saved = run_with_env(
        &root,
        &[
            "saves",
            "discover",
            "--game",
            &game_arg,
            "--save-root",
            &save_root.display().to_string(),
        ],
        &env,
    );
    let saved_text = String::from_utf8_lossy(&saved.stdout);
    assert!(saved_text.contains("seventh_01.sv7"), "{saved_text}");
    assert!(!saved_text.contains("notes.txt"), "the package save rule ignores other files: {saved_text}");
    let backup_dir = root.join("save-backups");
    let snapshot = run_with_env(
        &root,
        &[
            "saves",
            "snapshot",
            "--game",
            &game_arg,
            "--save-root",
            &save_root.display().to_string(),
            "--save-backup-dir",
            &backup_dir.display().to_string(),
        ],
        &env,
    );
    let snapshot_text = String::from_utf8_lossy(&snapshot.stdout);
    let snapshot_dir = snapshot_text
        .lines()
        .find_map(|line| line.strip_prefix("snapshot: "))
        .expect("snapshot output names its directory")
        .trim()
        .to_string();
    assert!(snapshot_dir.starts_with(&backup_dir.display().to_string()), "{snapshot_dir}");
    let snapshot_files: Vec<String> = fs::read_dir(&snapshot_dir)
        .expect("read snapshot directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert!(snapshot_files.iter().any(|name| name == "seventh_01.sv7"), "{snapshot_files:?}");
    assert!(
        !snapshot_files.iter().any(|name| name == "seventh_old.sv7" || name == "seventh_bak_01.sv7"),
        "package snapshot exclusions omit matching saves: {snapshot_files:?}"
    );
    assert!(snapshot_files.iter().any(|name| name == "profile.dat"), "the extra snapshot file is kept: {snapshot_files:?}");
    assert!(!snapshot_files.iter().any(|name| name == "notes.txt"), "{snapshot_files:?}");
    fs::write(save_root.join("seventh_01.sv7"), b"changed").expect("modify save fixture");
    run_with_env(
        &root,
        &[
            "saves",
            "restore",
            &snapshot_dir,
            "--yes",
            "--force",
            "--game",
            &game_arg,
            "--save-root",
            &save_root.display().to_string(),
            "--save-backup-dir",
            &backup_dir.display().to_string(),
        ],
        &env,
    );
    assert_eq!(fs::read(save_root.join("seventh_01.sv7")).expect("read restored save"), b"save");
    let layout_output = run_with_env(
        &root,
        &[
            "saves",
            "layout",
            &save_root.join("seventh_01.sv7").display().to_string(),
            "--json",
        ],
        &env,
    );
    let layout_json: serde_json::Value =
        serde_json::from_slice(&layout_output.stdout).expect("parse save layout");
    assert!(
        layout_json.to_string().contains("hello"),
        "the package-declared codec module decrypted the save body in the sandbox: {layout_json}"
    );
    let unsafe_save = root.join("unsafe_01.sv7");
    fs::write(&unsafe_save, b"save").expect("write unsafe save fixture");
    let denied = run_failing_with_env(
        &root,
        &["saves", "layout", &unsafe_save.display().to_string()],
        &env,
    );
    let denied_text = format!(
        "{}{}",
        String::from_utf8_lossy(&denied.stdout),
        String::from_utf8_lossy(&denied.stderr)
    );
    assert!(
        denied_text.contains("sandbox") || denied_text.contains("execution failed"),
        "a codec module reading outside the install root is refused: {denied_text}"
    );
    let invalid_save = root.join("invalid_01.sv7");
    fs::write(&invalid_save, b"save").expect("write invalid save fixture");
    let invalid = run_failing_with_env(
        &root,
        &["saves", "layout", &invalid_save.display().to_string()],
        &env,
    );
    let invalid_text = format!(
        "{}{}",
        String::from_utf8_lossy(&invalid.stdout),
        String::from_utf8_lossy(&invalid.stderr)
    );
    assert!(
        invalid_text.contains("invalid response") && invalid_text.contains("bytes_hex"),
        "a codec module returning an invalid response is refused: {invalid_text}"
    );
    let payload = root.join("seventh-mod.zip");
    write_zip(
        &payload,
        &[
            ("Thing.asi", b"asi"),
            ("Pack.sev", b"sev"),
            ("Lib.sv7lib", b"lib"),
            ("Shared.sv7shared", b"shared"),
            ("SeventhProxy.dll", b"replaced"),
            ("Seventh.exe", b"replaced"),
            (
                "SevReadme.txt",
                b"Manual install:\n- Copy the folder SevPayload to specialdest.\n",
            ),
            ("SevPayload/Sev.dat", b"sev"),
        ],
    );
    let proposed = run_failing_with_env(
        &root,
        &[
            "operation",
            "propose-deploy",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let proposed_text = format!(
        "{}{}",
        String::from_utf8_lossy(&proposed.stdout),
        String::from_utf8_lossy(&proposed.stderr)
    );
    assert!(
        proposed_text.contains("seventh.validator")
            && proposed_text.contains("policy violation"),
        "a package plugin rejects an invalid proposed operation: {proposed_text}"
    );
    let preview = run_with_env(
        &root,
        &[
            "dry-install",
            &payload.display().to_string(),
            "--game",
            &game_arg,
        ],
        &env,
    );
    let preview_text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview_text.contains("plugins") && preview_text.contains("custom"),
        "the preview shows both package-defined destinations: {preview_text}"
    );
    assert!(
        preview_text.contains("SevPayload")
            && preview_text.contains("readme-routed/seventh-mod"),
        "a readme destination word declared by the package resolves through its destination map: {preview_text}"
    );
    run_with_env(
        &root,
        &["import", &payload.display().to_string(), "--game", &game_arg],
        &env,
    );
    let info = run_with_env(
        &root,
        &["mod", "info", "seventh-mod", "--game", &game_arg, "--json"],
        &env,
    );
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let roots = info.pointer("/roots").and_then(serde_json::Value::as_array).expect("roots");
    assert!(
        roots.iter().any(|root| root.pointer("/target").and_then(serde_json::Value::as_str) == Some("plugins")),
        "the package destination map places the ASI in plugins: {info}"
    );
    assert!(
        roots.iter().any(|root| {
            root.pointer("/target")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|target| target.starts_with("custom/"))
        }),
        "the package component id routes to its own destination: {info}"
    );
    let manual: &Vec<serde_json::Value> = info
        .get("manual_payloads")
        .and_then(serde_json::Value::as_array)
        .expect("manual payloads");
    assert!(
        manual.iter().any(|payload| {
            payload.get("path").and_then(serde_json::Value::as_str) == Some("Lib.sv7lib")
                && payload.get("tool").and_then(serde_json::Value::as_str) == Some("SeventhTool")
        }),
        "the package compatibility rule makes the .sv7lib payload a manual step: {info}"
    );
    assert!(
        manual.iter().any(|payload| {
            payload.get("path").and_then(serde_json::Value::as_str)
                == Some("Shared.sv7shared")
                && payload.get("tool").and_then(serde_json::Value::as_str) == Some("SharedTool")
        }),
        "a dependency package contributes compatibility rules to the external game: {info}"
    );
    assert!(
        manual.iter().any(|payload| {
            payload.get("path").and_then(serde_json::Value::as_str) == Some("Seventh.exe")
                && payload.get("tool").and_then(serde_json::Value::as_str)
                    == Some("game executable")
        }),
        "the package-declared game executable is flagged as a manual game executable replacement: {info}"
    );
    let second_payload = root.join("alpha-mod.zip");
    write_zip(
        &second_payload,
        &[("Alpha.sev", b"sev"), ("Thing.asi", b"asi")],
    );
    run_with_env(
        &root,
        &["import", &second_payload.display().to_string(), "--game", &game_arg],
        &env,
    );

    // Materializing a run deploys the placed files and cleanup removes them.
    let mod_config = game
        .join(".sa-mod-manager")
        .join("mods")
        .join("seventh-mod")
        .join("mod.json");
    run_with_env(
        &root,
        &[
            "profile-add",
            "default",
            &mod_config.display().to_string(),
            "--game",
            &game_arg,
        ],
        &env,
    );
    let second_config = game
        .join(".sa-mod-manager")
        .join("mods")
        .join("alpha-mod")
        .join("mod.json");
    run_with_env(
        &root,
        &[
            "profile-add",
            "default",
            &second_config.display().to_string(),
            "--game",
            &game_arg,
        ],
        &env,
    );
    run_with_env(
        &root,
        &["profile-order", "default", "seventh-mod", "1", "--game", &game_arg],
        &env,
    );
    run_with_env(
        &root,
        &["profile-order", "default", "alpha-mod", "2", "--game", &game_arg],
        &env,
    );
    let order = run_with_env(
        &root,
        &["load-order", "default", "--json", "--game", &game_arg],
        &env,
    );
    let order: serde_json::Value = serde_json::from_slice(&order.stdout).expect("parse load order");
    assert_eq!(
        order.pointer("/order/0/id").and_then(serde_json::Value::as_str),
        Some("seventh-mod"),
        "the planner keeps the order the user set, like a run does: {order}"
    );
    assert_eq!(
        order.pointer("/order/1/id").and_then(serde_json::Value::as_str),
        Some("alpha-mod"),
        "{order}"
    );
    let preflight = run_with_env(
        &root,
        &["preflight", "default", "--json", "--game", &game_arg],
        &env,
    );
    let preflight: serde_json::Value =
        serde_json::from_slice(&preflight.stdout).expect("parse preflight json");
    let warnings = preflight
        .pointer("/warnings")
        .and_then(serde_json::Value::as_array)
        .expect("preflight warnings");
    assert!(
        warnings
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|warning| warning.contains("SeventhLoader.dat")),
        "a dependency package's hazard rule runs in preflight: {preflight}"
    );
    assert!(
        warnings
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|warning| warning.contains("Thing.asi")),
        "two external-package mods claiming one target are reported as a conflict: {preflight}"
    );
    assert!(
        warnings
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|warning| warning.contains("seventh plugin conflict warning")),
        "a package conflict-analysis plugin contributes preflight warnings: {preflight}"
    );
    run_with_env(&root, &["prepare-run", "default", "--game", &game_arg], &env);
    assert!(game.join("plugins").join("Thing.asi").is_file());
    assert!(game.join("custom").join("seventh-mod").join("Pack.sev").is_file());
    assert_eq!(
        fs::read(game.join("Seventh.exe")).expect("read protected game executable"),
        b"exe",
        "package discovery protects the game executable from an ordinary mod copy"
    );
    assert_eq!(
        fs::read(game.join("SeventhProxy.dll")).expect("read protected loader"),
        b"dll",
        "package discovery protects the declared loader from an ordinary mod copy"
    );
    let adopted = run_with_env(
        &root,
        &["adopt", "--json", "--game", &game_arg],
        &env,
    );
    let adopted_json: serde_json::Value = serde_json::from_slice(&adopted.stdout).expect("parse adopt json");
    assert_eq!(
        adopted_json
            .pointer("/candidates/0/folder")
            .and_then(serde_json::Value::as_str),
        Some("plugins")
    );
    assert!(
        adopted_json
            .pointer("/warnings/0")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|warning| warning.contains("the-seventh-game")),
        "{adopted_json}"
    );
    let journals = game.join(".sa-mod-manager").join("journals");
    let journal = fs::read_dir(&journals)
        .expect("read journals")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|extension| extension == "journal"))
        .expect("a run journal");
    run_with_env(
        &root,
        &["rollback", &journal.display().to_string(), "--game", &game_arg],
        &env,
    );
    assert!(!game.join("plugins").join("Thing.asi").exists());
    assert!(!game.join("custom").join("seventh-mod").join("Pack.sev").exists());
    let prepared = run_with_env(
        &root,
        &["prepare-run", "default", "--json", "--game", &game_arg],
        &env,
    );
    let prepared: serde_json::Value =
        serde_json::from_slice(&prepared.stdout).expect("parse prepare-run json");
    let journal = prepared
        .pointer("/journal")
        .and_then(serde_json::Value::as_str)
        .expect("prepare-run report names its journal")
        .to_string();
    assert!(game.join("plugins").join("Thing.asi").is_file());
    run_with_env(
        &root,
        &["cleanup-run", &journal, "--game", &game_arg],
        &env,
    );
    assert!(!game.join("plugins").join("Thing.asi").exists());
    assert!(!game.join("custom").join("seventh-mod").join("Pack.sev").exists());
    let wrap_path = root.join("seventh-mod.wrap");
    run_with_env(
        &root,
        &[
            "wrap",
            "export",
            "seventh-mod",
            "--output",
            &wrap_path.display().to_string(),
            "--game",
            &game_arg,
        ],
        &env,
    );
    let wrap_other_game = root.join("WrapOtherGame");
    fs::create_dir_all(&wrap_other_game).expect("create wrap other game folder");
    fs::write(wrap_other_game.join("gta_sa.exe"), b"exe").expect("write wrap other exe");
    let refused_wrap = run_failing_with_env(
        &root,
        &[
            "dry-install",
            &wrap_path.display().to_string(),
            "--game",
            &wrap_other_game.display().to_string(),
        ],
        &env,
    );
    let refused_wrap_text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused_wrap.stdout),
        String::from_utf8_lossy(&refused_wrap.stderr)
    );
    assert!(
        refused_wrap_text.contains("The Seventh Game")
            && refused_wrap_text.contains("GTA San Andreas"),
        "the external game's wrap is refused by another game: {refused_wrap_text}"
    );
    fs::remove_dir_all(&wrap_other_game).expect("remove wrap other game folder");

    // Removing the package removes the game from discovery while preserving
    // the profile and the player's saves.
    fs::remove_dir_all(&package).expect("remove package");
    let after_removal = run_with_env(
        &root,
        &["games", "--roots", &root.display().to_string(), "--json"],
        &env,
    );
    let after: serde_json::Value = serde_json::from_slice(&after_removal.stdout).expect("parse games json");
    assert!(
        !after
            .as_array()
            .expect("games array")
            .iter()
            .any(|entry| entry.pointer("/adapter").and_then(serde_json::Value::as_str) == Some("the-seventh-game")),
        "the external game is no longer discovered without its package: {after}"
    );
    assert!(game.join(".sa-mod-manager").join("profiles").join("default.json").is_file());
    assert_eq!(fs::read(save_root.join("seventh_01.sv7")).expect("read preserved save"), b"save");
    let missing_adapter = run_failing_with_env(
        &root,
        &["game", "--install", "The Seventh Game"],
        &env,
    );
    let missing_text = format!(
        "{}{}",
        String::from_utf8_lossy(&missing_adapter.stdout),
        String::from_utf8_lossy(&missing_adapter.stderr)
    );
    assert!(
        missing_text.contains("missing adapter")
            && missing_text.contains("the-seventh-game"),
        "a registered external game without its package reports a missing adapter: {missing_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_external_package_game_can_be_launched_through_its_package()
{
    // A real launch runs an executable the compiled manager has never heard of:
    // `ping.exe` copied under the package's game executable name runs for longer
    // than the direct-game quick-exit window and exits successfully. Windows
    // only; other platforms have no `ping.exe` path to copy.
    let ping = std::path::PathBuf::from(r"C:\Windows\System32\ping.exe");
    if !ping.is_file()
    {
        return;
    }
    let root = temp_root("external-game-launch");
    let game = root.join("SeventhGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::copy(&ping, game.join("Seventh.exe")).expect("copy launch fixture");
    fs::write(game.join("SeventhProxy.dll"), b"dll").expect("write loader fixture");
    let package = root.join("packages").join("seventh-game");
    fs::create_dir_all(&package).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"seventh-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-seventh-game\"\ncapabilities = [\"discovery\", \"launch\", \"variants\", \"plugins\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::create_dir_all(package.join("plugins")).expect("create launch plugin folder");
    let launch_plugin_response = r#"{"accepted":true,"reason":"ok"}"#;
    let launch_plugin_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        launch_plugin_response.replace('"', "\\\""),
        launch_plugin_response.len()
    );
    fs::write(
        package.join("plugins").join("launch.wasm"),
        wat::parse_str(&launch_plugin_wat).expect("compile launch plugin"),
    )
    .expect("write launch plugin module");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.launch\"\nmodule = \"plugins/launch.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_launch\"]\n",
    )
    .expect("write launch plugin spec");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Seventh.exe\"]\nloaders = [\"SeventhProxy.dll\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"seventh-classic\"\ndisplay_name = \"Seventh Classic\"\nexecutables = [\"Seventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("launch.toml"),
        "[launch]\ndirect_programs = [\"Seventh.exe\"]\n",
    )
    .expect("write launch policy");
    let packages_arg = root.join("packages").display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let game_arg = game.display().to_string();
    let engine = run_with_env(
        &root,
        &["engine", "inspect", "--json", "--game", &game_arg],
        &env,
    );
    let engine: serde_json::Value = serde_json::from_slice(&engine.stdout).expect("parse engine json");
    assert_eq!(
        engine.pointer("/adapter").and_then(serde_json::Value::as_str),
        Some("the-seventh-game"),
        "engine inspection names the external package game: {engine}"
    );
    assert!(
        engine
            .pointer("/loader_files")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|files| files.iter().any(|name| name.as_str() == Some("SeventhProxy.dll"))),
        "engine inspection recognizes the package-declared loader: {engine}"
    );
    run_with_env(&root, &["init", "--game", &game_arg], &env);
    let doctor = doctor_with_a_save_folder(&root, &game_arg, &env);
    let findings = doctor
        .pointer("/findings")
        .and_then(serde_json::Value::as_array)
        .expect("doctor findings");
    assert!(
        !findings.iter().any(|finding| {
            finding
                .pointer("/title")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|title| title.contains("CLEO") || title.contains("ModLoader"))
        }),
        "a minimal external package gets no San Andreas doctor findings: {doctor}"
    );
    run_with_env(
        &root,
        &[
            "profile-variant",
            "default",
            "seventh-classic",
            "--game",
            &game_arg,
        ],
        &env,
    );
    run_with_env(
        &root,
        &[
            "profile-args",
            "default",
            "-n",
            "18",
            "127.0.0.1",
            "--game",
            &game_arg,
        ],
        &env,
    );
    let launched = run_with_env(
        &root,
        &["prepare-run", "default", "--launch", "--json", "--game", &game_arg],
        &env,
    );
    let report: serde_json::Value =
        serde_json::from_slice(&launched.stdout).expect("parse prepare-run json");
    assert_eq!(
        report.pointer("/launched").and_then(serde_json::Value::as_bool),
        Some(true),
        "the external package executable is launched and waited on: {report}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_root_matched_by_a_compiled_adapter_and_external_package_is_reported_ambiguous()
{
    let root = temp_root("ambiguous-external-game");
    let game = root.join("SeventhGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write compiled fixture");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write external fixture");
    let package = root.join("packages").join("seventh-game");
    fs::create_dir_all(&package).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"seventh-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-seventh-game\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Seventh.exe\"]\n",
    )
    .expect("write discovery spec");
    let compiled_package = root.join("packages").join("gta-iv");
    fs::create_dir_all(&compiled_package).expect("create compiled package folder");
    fs::write(
        compiled_package.join("package.toml"),
        "id = \"gta-iv\"\nversion = \"0.1.0\"\ncontract = \"1.0\"\nadapter = \"gta-iv\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write compiled package manifest");
    fs::write(
        compiled_package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"GTAIV.exe\"]\n",
    )
    .expect("write compiled discovery spec");
    let packages_arg = root.join("packages").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str())];
    let output = run_with_env(
        &root,
        &["games", "--roots", &root.display().to_string(), "--json"],
        &env,
    );
    let listing: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse games json");
    let ambiguous = listing
        .as_array()
        .expect("games array")
        .iter()
        .find(|entry| entry.pointer("/kind").and_then(serde_json::Value::as_str) == Some("ambiguous"))
        .expect("the ambiguous root is reported");
    let games = ambiguous
        .pointer("/games")
        .and_then(serde_json::Value::as_array)
        .expect("ambiguous games list");
    assert!(
        games.iter().any(|game| game.as_str() == Some("gta-iv"))
            && games.iter().any(|game| game.as_str() == Some("the-seventh-game")),
        "{games:?}"
    );
    // A command addressing that folder refuses the ambiguity instead of
    // silently picking one game's adapter behavior.
    let refused = run_failing_with_env(&root, &["game", &game.display().to_string()], &env);
    let refused_text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        refused_text.contains("matches more than one game")
            && refused_text.contains("gta-iv")
            && refused_text.contains("the-seventh-game"),
        "an ambiguous root is refused for commands: {refused_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_registered_game_without_its_package_names_what_is_missing()
{
    let root = temp_root("registered-missing-package");
    let game = root.join("GtaIv");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write game executable");
    let packages = root.join("packages");
    let package = packages.join("gta-iv");
    fs::create_dir_all(&package).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"gta-iv\"\nversion = \"0.1.0\"\ncontract = \"1.0\"\nadapter = \"gta-iv\"\ncapabilities = [\"discovery\", \"variants\", \"game\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"GTAIV.exe\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"iv-test\"\ndisplay_name = \"GTA IV\"\nexecutables = [\"GTAIV.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(package.join("game.toml"), "[game]\nname = \"GTA IV / EFLC\"\n")
        .expect("write game metadata");
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    run_with_env(
        &root,
        &["games", "--roots", &root.display().to_string(), "--register"],
        &env,
    );
    fs::remove_dir_all(&package).expect("remove package");
    let missing = run_failing_with_env(&root, &["game", "--install", "GTA IV / EFLC"], &env);
    let missing_text = format!(
        "{}{}",
        String::from_utf8_lossy(&missing.stdout),
        String::from_utf8_lossy(&missing.stderr)
    );
    assert!(
        missing_text.contains("missing adapter") && missing_text.contains("gta-iv"),
        "a compiled game without its package reports a missing adapter: {missing_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_preset_mix_never_writes_over_the_preset_it_reads()
{
    // `preset mix base overlay --output base` replaced the base preset in
    // place, with no backup: a ReShade preset mixed "into itself" lost its
    // original values. Naming the overlay as the output lost every overlay
    // setting the mix did not pick. A derived file goes to a new path.
    let root = temp_root("preset-mix-over-input");
    fs::create_dir_all(&root).expect("create fixture");
    let base = root.join("Base.ini");
    let overlay = root.join("Overlay.ini");
    fs::write(&base, "[Effect]\nStrength=1\n").expect("write base");
    fs::write(&overlay, "[Effect]\nStrength=2\nRadius=5\n").expect("write overlay");
    let base_arg = base.display().to_string();
    let overlay_arg = overlay.display().to_string();

    for output in [base.display().to_string(), overlay.display().to_string().to_uppercase()]
    {
        let ran = run_failing(&root, &["preset", "mix", &base_arg, &overlay_arg, "--output", &output]);
        assert!(!ran.status.success(), "writing over {output} is refused");
    }

    assert_eq!(fs::read_to_string(&base).expect("read base"), "[Effect]\nStrength=1\n");
    assert_eq!(fs::read_to_string(&overlay).expect("read overlay"), "[Effect]\nStrength=2\nRadius=5\n");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_executable_plugin_cannot_read_outside_the_install_through_the_binary()
{
    let root = temp_root("plugin-unsafe-read");
    let game = root.join("UnsafeGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("UnsafeSeventh.exe"), b"exe").expect("write game executable");
    fs::write(root.join("outside.txt"), b"secret").expect("write outside file");
    let package = root.join("packages").join("seventh-unsafe-plugin");
    fs::create_dir_all(package.join("plugins")).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"seventh-unsafe-plugin\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-unsafe-plugin\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"plugins\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"UnsafeSeventh.exe\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"unsafe-classic\"\ndisplay_name = \"Unsafe Classic\"\nexecutables = [\"UnsafeSeventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("game.toml"),
        "[game]\nname = \"Unsafe Seventh\"\n",
    )
    .expect("write game metadata");
    fs::write(
        package.join("placement.toml"),
        "[destinations]\n\"direct-managed\" = \"mods/{package}\"\n",
    )
    .expect("write placement spec");
    let unsafe_wat = r#"(module
        (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (global $next (mut i32) (i32.const 4096))
        (func (export "alloc") (param $len i32) (result i32)
            (local $ptr i32)
            (local.set $ptr (global.get $next))
            (global.set $next (i32.add (local.get $ptr) (local.get $len)))
            (local.get $ptr))
        (data (i32.const 256) "../outside.txt")
        (func (export "run") (param i32 i32) (result i64)
            (if (i32.lt_s
                    (call $read_file (i32.const 256) (i32.const 14) (i32.const 512) (i32.const 16))
                    (i32.const 0))
                (then (unreachable)))
            (i64.const 0)))"#;
    fs::write(
        package.join("plugins").join("unsafe.wasm"),
        wat::parse_str(unsafe_wat).expect("compile unsafe plugin module"),
    )
    .expect("write unsafe plugin module");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.unsafe-archive\"\nmodule = \"plugins/unsafe.wasm\"\ncontract = \"1.0\"\noperations = [\"transform_archive_entry\"]\n",
    )
    .expect("write plugin spec");
    let payload = root.join("unsafe-mod.zip");
    write_zip(&payload, &[("Thing.bin", b"data")]);
    let packages_arg = root.join("packages").display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let failed = run_failing_with_env(
        &root,
        &[
            "import",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let failed_text = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        failed_text.contains("execution failed") || failed_text.contains("outside"),
        "a plugin read outside the install root is refused through the binary: {failed_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_executable_classifier_plugin_routes_entries_through_the_binary()
{
    let root = temp_root("plugin-classifier");
    let game = root.join("ClassifierGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("ClassifierSeventh.exe"), b"exe").expect("write game executable");
    let package = root.join("packages").join("seventh-classifier");
    fs::create_dir_all(package.join("plugins")).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"seventh-classifier\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"seventh-classifier\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"plugins\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"ClassifierSeventh.exe\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"classifier-classic\"\ndisplay_name = \"Classifier Classic\"\nexecutables = [\"ClassifierSeventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("game.toml"),
        "[game]\nname = \"Classifier Seventh\"\n",
    )
    .expect("write game metadata");
    fs::write(
        package.join("placement.toml"),
        "[destinations]\n\"seventh-mod\" = \"custom/{package}\"\n",
    )
    .expect("write placement spec");
    let response = r#"{"component":"seventh-mod"}"#;
    let classifier_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        response.replace('"', "\\\""),
        response.len()
    );
    fs::write(
        package.join("plugins").join("classifier.wasm"),
        wat::parse_str(&classifier_wat).expect("compile classifier plugin"),
    )
    .expect("write classifier plugin module");
    let invalid_response = r#"{"accepted":"yes"}"#;
    let invalid_verdict_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        invalid_response.replace('"', "\\\""),
        invalid_response.len()
    );
    fs::write(
        package.join("plugins").join("invalid-verdict.wasm"),
        wat::parse_str(&invalid_verdict_wat).expect("compile invalid verdict plugin"),
    )
    .expect("write invalid verdict plugin module");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.classifier\"\nmodule = \"plugins/classifier.wasm\"\ncontract = \"1.0\"\noperations = [\"classify_entry\"]\n\n[[plugin]]\nid = \"seventh.invalid\"\nmodule = \"plugins/invalid-verdict.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_proposal\"]\n",
    )
    .expect("write plugin spec");
    let payload = root.join("classifier-mod.zip");
    write_zip(&payload, &[("Thing.asi", b"data")]);
    let packages_arg = root.join("packages").display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let preview = run_with_env(
        &root,
        &[
            "dry-install",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let preview_text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview_text.contains("custom"),
        "the executable classifier plugin routes the entry to the package destination: {preview_text}"
    );
    let invalid_verdict = run_failing_with_env(
        &root,
        &[
            "operation",
            "propose-deploy",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let invalid_text = format!(
        "{}{}",
        String::from_utf8_lossy(&invalid_verdict.stdout),
        String::from_utf8_lossy(&invalid_verdict.stderr)
    );
    assert!(
        invalid_text.contains("seventh.invalid") && invalid_text.contains("invalid proposal verdict"),
        "a plugin returning a malformed proposal verdict is refused through the binary: {invalid_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_deployment_plan_plugin_can_reject_a_prepare_run_through_the_binary()
{
    let root = temp_root("plugin-deployment-plan");
    let game = root.join("PlanGate");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("PlanGateSeventh.exe"), b"exe").expect("write game executable");
    let package = root.join("packages").join("plan-gate");
    fs::create_dir_all(package.join("plugins")).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"plan-gate\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"plan-gate\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"plugins\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"PlanGateSeventh.exe\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"plan-gate-classic\"\ndisplay_name = \"Plan Gate Classic\"\nexecutables = [\"PlanGateSeventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("game.toml"),
        "[game]\nname = \"Plan Gate Seventh\"\n",
    )
    .expect("write game metadata");
    fs::write(
        package.join("placement.toml"),
        "[destinations]\n\"direct-managed\" = \"mods/{package}\"\n",
    )
    .expect("write placement spec");
    let response = r#"{"accepted":false,"reason":"plan policy violation"}"#;
    let plugin_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        response.replace('"', "\\\""),
        response.len()
    );
    fs::write(
        package.join("plugins").join("plan.wasm"),
        wat::parse_str(&plugin_wat).expect("compile plan plugin"),
    )
    .expect("write plan plugin module");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"seventh.plan\"\nmodule = \"plugins/plan.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_deployment_plan\"]\n",
    )
    .expect("write plugin spec");
    let packages_arg = root.join("packages").display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let game_arg = game.display().to_string();
    run_with_env(&root, &["init", "--game", &game_arg], &env);
    let rejected = run_failing_with_env(
        &root,
        &["prepare-run", "default", "--game", &game_arg],
        &env,
    );
    let rejected_text = format!(
        "{}{}",
        String::from_utf8_lossy(&rejected.stdout),
        String::from_utf8_lossy(&rejected.stderr)
    );
    assert!(
        rejected_text.contains("seventh.plan")
            && rejected_text.contains("plan policy violation"),
        "a package-declared plugin rejects the proposed deployment plan through the binary: {rejected_text}"
    );
    let journals = game.join(".sa-mod-manager").join("journals");
    assert!(
        !journals.exists()
            || fs::read_dir(&journals)
                .expect("read journals")
                .filter_map(|entry| entry.ok())
                .next()
                .is_none(),
        "a rejected deployment plan writes no run journal"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_third_party_plugin_package_enforces_all_rejection_paths()
{
    let root = temp_root("plugin-rejection-paths");
    let game = root.join("RejectionGame");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("RejectionSeventh.exe"), b"exe").expect("write game executable");
    fs::write(root.join("outside.txt"), b"secret").expect("write outside file");
    let package = root.join("packages").join("rejection-seventh");
    fs::create_dir_all(package.join("plugins")).expect("create package folder");
    fs::write(
        package.join("package.toml"),
        "id = \"rejection-seventh\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"rejection-seventh\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"launch\", \"plugins\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        package.join("launch.toml"),
        "[launch]\nstrategy = \"exe\"\ndirect_programs = [\"RejectionSeventh.exe\"]\n",
    )
    .expect("write launch policy");
    fs::write(
        package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"RejectionSeventh.exe\"]\n",
    )
    .expect("write discovery spec");
    fs::write(
        package.join("variants.toml"),
        "[[variant]]\nid = \"rejection-classic\"\ndisplay_name = \"Rejection Classic\"\nexecutables = [\"RejectionSeventh.exe\"]\n",
    )
    .expect("write variants spec");
    fs::write(
        package.join("game.toml"),
        "[game]\nname = \"Rejection Seventh\"\n",
    )
    .expect("write game metadata");
    fs::write(
        package.join("placement.toml"),
        "[destinations]\n\"direct-managed\" = \"mods/{package}\"\n",
    )
    .expect("write placement spec");
    let validator_response = r#"{"accepted":false,"reason":"policy violation"}"#;
    let validator_wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        validator_response.replace('"', "\\\""),
        validator_response.len()
    );
    fs::write(
        package.join("plugins").join("validator.wasm"),
        wat::parse_str(&validator_wat).expect("compile validator plugin"),
    )
    .expect("write validator plugin");
    let unsafe_wat = r#"(module
        (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (global $next (mut i32) (i32.const 4096))
        (func (export "alloc") (param $len i32) (result i32)
            (local $ptr i32)
            (local.set $ptr (global.get $next))
            (global.set $next (i32.add (local.get $ptr) (local.get $len)))
            (local.get $ptr))
        (data (i32.const 256) "../outside.txt")
        (func (export "run") (param i32 i32) (result i64)
            (if (i32.lt_s
                    (call $read_file (i32.const 256) (i32.const 14) (i32.const 512) (i32.const 16))
                    (i32.const 0))
                (then (unreachable)))
            (i64.const 0)))"#;
    fs::write(
        package.join("plugins").join("unsafe.wasm"),
        wat::parse_str(unsafe_wat).expect("compile unsafe plugin"),
    )
    .expect("write unsafe plugin");
    fs::write(
        package.join("plugins").join("empty.wasm"),
        wat::parse_str("(module)").expect("compile empty plugin"),
    )
    .expect("write contract-incompatible plugin");
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"rejection.future\"\nmodule = \"plugins/validator.wasm\"\ncontract = \"2.0\"\noperations = [\"validate_proposal\"]\n",
    )
    .expect("write incompatible plugin declaration");
    let packages_arg = root.join("packages").display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let listing = run_with_env(&root, &["packages", "--json"], &env);
    let packages_json: serde_json::Value =
        serde_json::from_slice(&listing.stdout).expect("parse packages json");
    let entry = packages_json
        .as_array()
        .and_then(|entries| {
            entries
                .iter()
                .find(|entry| entry.pointer("/id").and_then(serde_json::Value::as_str) == Some("rejection-seventh"))
        })
        .expect("the third-party plugin package is listed");
    assert_eq!(
        entry.pointer("/status").and_then(serde_json::Value::as_str),
        Some("rejected")
    );
    assert!(
        entry
            .pointer("/reason")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|reason| reason.contains("plugin") && reason.contains("2.0")),
        "an incompatible plugin contract is rejected by package loading: {entry}"
    );

    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"rejection.validator\"\nmodule = \"plugins/validator.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_proposal\", \"validate_deployment_plan\"]\n\n[[plugin]]\nid = \"rejection.unsafe\"\nmodule = \"plugins/unsafe.wasm\"\ncontract = \"1.0\"\noperations = [\"transform_archive_entry\"]\n",
    )
    .expect("rewrite plugin declaration");
    let payload = root.join("rejection-mod.zip");
    write_zip(&payload, &[("Thing.asi", b"data")]);
    let proposed = run_failing_with_env(
        &root,
        &[
            "operation",
            "propose-deploy",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let proposed_text = format!(
        "{}{}",
        String::from_utf8_lossy(&proposed.stdout),
        String::from_utf8_lossy(&proposed.stderr)
    );
    assert!(
        proposed_text.contains("rejection.validator")
            && proposed_text.contains("policy violation"),
        "a third-party plugin rejects an invalid proposed operation: {proposed_text}"
    );
    let direct_install = run_failing_with_env(
        &root,
        &[
            "install",
            &payload.display().to_string(),
            "--permanent",
            "--force",
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let direct_install_text = format!(
        "{}{}",
        String::from_utf8_lossy(&direct_install.stdout),
        String::from_utf8_lossy(&direct_install.stderr)
    );
    assert!(
        direct_install_text.contains("rejection.validator")
            && direct_install_text.contains("policy violation"),
        "a third-party plugin rejects a direct permanent install through the binary: {direct_install_text}"
    );
    let imported = run_failing_with_env(
        &root,
        &[
            "import",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let imported_text = format!(
        "{}{}",
        String::from_utf8_lossy(&imported.stdout),
        String::from_utf8_lossy(&imported.stderr)
    );
    assert!(
        imported_text.contains("execution failed") || imported_text.contains("outside"),
        "a third-party plugin cannot read outside the install through the binary: {imported_text}"
    );
    run_with_env(
        &root,
        &["init", "--game", &game.display().to_string()],
        &env,
    );
    let planned = run_failing_with_env(
        &root,
        &["prepare-run", "default", "--game", &game.display().to_string()],
        &env,
    );
    let planned_text = format!(
        "{}{}",
        String::from_utf8_lossy(&planned.stdout),
        String::from_utf8_lossy(&planned.stderr)
    );
    assert!(
        planned_text.contains("rejection.validator")
            && planned_text.contains("policy violation"),
        "a third-party plugin rejects an invalid proposed deployment plan through the binary: {planned_text}"
    );
    let journals = game.join(".sa-mod-manager").join("journals");
    assert!(
        !journals.exists()
            || fs::read_dir(&journals)
                .expect("read journals")
                .filter_map(|entry| entry.ok())
                .next()
                .is_none(),
        "a rejected deployment plan writes no run journal"
    );
    fs::write(
        package.join("plugins.toml"),
        "[[plugin]]\nid = \"rejection.validator\"\nmodule = \"plugins/validator.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_proposal\"]\n\n[[plugin]]\nid = \"rejection.incompatible\"\nmodule = \"plugins/empty.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_launch\"]\n",
    )
    .expect("rewrite plugin declaration for runtime contract check");
    let incompatible = run_failing_with_env(
        &root,
        &[
            "prepare-run",
            "default",
            "--launch",
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let incompatible_text = format!(
        "{}{}",
        String::from_utf8_lossy(&incompatible.stdout),
        String::from_utf8_lossy(&incompatible.stderr)
    );
    assert!(
        incompatible_text.contains("rejection.incompatible")
            && (incompatible_text.contains("sandbox")
                || incompatible_text.contains("contract")
                || incompatible_text.contains("export")),
        "a third-party plugin missing the runtime contract exports is refused through the binary: {incompatible_text}"
    );
    let launch_check = run_failing_with_env(
        &root,
        &[
            "launch-check",
            "--game",
            &game.display().to_string(),
            "--executable",
            &game.join("RejectionSeventh.exe").display().to_string(),
            "--",
            "-windowed",
        ],
        &env,
    );
    let launch_check_text = format!(
        "{}{}",
        String::from_utf8_lossy(&launch_check.stdout),
        String::from_utf8_lossy(&launch_check.stderr)
    );
    assert!(
        launch_check_text.contains("rejection.incompatible")
            && (launch_check_text.contains("sandbox")
                || launch_check_text.contains("contract")
                || launch_check_text.contains("export")),
        "the shim launch-check refuses the same package launch policy through the binary: {launch_check_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn removing_all_packages_leaves_no_compiled_gta_behavior()
{
    let root = temp_root("no-packages");
    let game = root.join("RemovedGta");
    fs::create_dir_all(game.join("CLEO").join("cleo_plugins")).expect("create game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write game executable");
    fs::write(game.join("modloader.asi"), b"asi").expect("write loader fixture");
    let packages = root.join("packages");
    fs::create_dir_all(&packages).expect("create empty package roots");
    let payload = root.join("mod.zip");
    write_zip(
        &payload,
        &[
            ("Thing.asi", b"asi"),
            ("speedo.cs", b"cs"),
            ("handling.cfg", b"cfg"),
            ("main.scm", b"scm"),
            ("README.txt", b"copy the plugin folder to the folder where gta sa exe is"),
        ],
    );
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let listing = run_with_env(&root, &["games", "--roots", &root.display().to_string(), "--json"], &env);
    let games: serde_json::Value = serde_json::from_slice(&listing.stdout).expect("parse games json");
    let entries = games.as_array().expect("games list");
    assert!(
        matches!(entries.as_slice(), [entry] if entry["kind"] == "package-problem" && entry["problem"] == "no-game-package"),
        "no package means no discovered game, and one entry that says why: {games}"
    );

    let inspected = run_with_env(&root, &["game", &game.display().to_string()], &env);
    let inspected_text = String::from_utf8_lossy(&inspected.stdout);
    assert!(
        inspected_text.contains("Game executable") && inspected_text.contains("missing"),
        "the package-less game reports missing executable data: {inspected_text}"
    );
    assert!(
        !inspected_text.contains("cleo runtime") && !inspected_text.contains("game version"),
        "no compiled CLEO or game-version behavior remains: {inspected_text}"
    );

    let planned = run_with_env(
        &root,
        &["dry-install", &payload.display().to_string(), "--game", &game.display().to_string()],
        &env,
    );
    let planned_text = String::from_utf8_lossy(&planned.stdout);
    assert!(
        planned_text.contains("operations:\n  none"),
        "no compiled placement rules remain: {planned_text}"
    );
    assert!(
        !planned_text.contains("modloader/") && !planned_text.contains("CLEO/"),
        "no compiled GTA targets are planned: {planned_text}"
    );

    let analyzed = run_with_env(
        &root,
        &["analyze", &payload.display().to_string(), "--game", &game.display().to_string()],
        &env,
    );
    let analyzed_text = String::from_utf8_lossy(&analyzed.stdout);
    assert!(
        analyzed_text.contains("component_paths:\n  none")
            && analyzed_text.contains("install candidates:\n  none detected")
            && analyzed_text.contains("risks:\n  none"),
        "no compiled component/risk classification remains: {analyzed_text}"
    );
    assert!(
        analyzed_text.contains("target not found")
            && !analyzed_text.contains("readme instructions:\n  none"),
        "the package-less readme line stays unresolved instead of matching compiled GTA root phrases: {analyzed_text}"
    );
    assert!(
        analyzed_text.contains("manual placement")
            && !analyzed_text.contains("OpenIV")
            && !analyzed_text.contains("patcher"),
        "no compiled manual tool rules remain: {analyzed_text}"
    );

    let adopted = run_with_env(
        &root,
        &["adopt", "--game", &game.display().to_string()],
        &env,
    );
    let adopted_text = String::from_utf8_lossy(&adopted.stdout);
    assert!(
        adopted_text.contains("candidate folders: 0")
            && adopted_text.contains("root plugins (unmanaged): 0")
            && adopted_text.contains("No loaded package recognizes this game folder"),
        "no compiled ModLoader adoption fallback remains: {adopted_text}"
    );
    assert!(
        !adopted_text.contains("modloader.asi")
            && !adopted_text.contains("No modloader/ folder found"),
        "the package-less adopt report has no compiled GTA inventory: {adopted_text}"
    );

    let bootstrapped = run_with_env(
        &root,
        &["bootstrap", "verify", "--game", &game.display().to_string(), "--json"],
        &env,
    );
    let bootstrapped: serde_json::Value =
        serde_json::from_slice(&bootstrapped.stdout).expect("parse bootstrap json");
    assert_eq!(
        bootstrapped.pointer("/checks").and_then(serde_json::Value::as_array).map(Vec::len),
        Some(0),
        "no compiled bootstrap checks remain without packages: {bootstrapped}"
    );

    let doctor = run_failing_with_env(
        &root,
        &["doctor", "--game", &game.display().to_string()],
        &env,
    );
    let doctor_text = String::from_utf8_lossy(&doctor.stdout);
    assert!(
        doctor_text.contains("summary: 0 error(s), 1 warning(s), 0 info(s)")
            && doctor_text.contains("no loaded game package recognizes this folder")
            && doctor_text.contains("packages install"),
        "the only finding without packages is that none recognizes the folder, and what to do: {doctor_text}"
    );
    assert!(
        !doctor_text.contains("CLEO") && !doctor_text.contains("modloader"),
        "the package-less doctor has no compiled GTA findings: {doctor_text}"
    );

    let preflight = run_with_env(
        &root,
        &["preflight", "default", "--game", &game.display().to_string()],
        &env,
    );
    let preflight_text = String::from_utf8_lossy(&preflight.stdout);
    assert!(
        preflight_text.contains("blockers: none")
            && preflight_text.contains("no loaded game package recognizes this folder"),
        "no compiled preflight blockers remain without packages, and the missing package is named: {preflight_text}"
    );

    let initialised = run_failing_with_env(
        &root,
        &["init", "--game", &game.display().to_string()],
        &env,
    );
    let initialised_text = format!(
        "{}{}",
        String::from_utf8_lossy(&initialised.stdout),
        String::from_utf8_lossy(&initialised.stderr)
    );
    assert!(
        initialised_text.contains("no loaded package recognizes a declared game executable"),
        "package-less init reports the missing game package: {initialised_text}"
    );

    let save_fixture = root.join("progress_fixture.b");
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("packages")
            .join("gta-sa")
            .join("fixtures")
            .join("progress_fixture.b"),
        &save_fixture,
    )
    .expect("copy save fixture");
    let inspected_save = run_failing_with_env(
        &root,
        &["saves", "inspect", &save_fixture.display().to_string()],
        &env,
    );
    let inspected_save_text = format!(
        "{}{}",
        String::from_utf8_lossy(&inspected_save.stdout),
        String::from_utf8_lossy(&inspected_save.stderr)
    );
    assert!(
        inspected_save_text.contains("no loaded game package knows a save with the name and size of"),
        "package-less save inspection reports the missing package capability: {inspected_save_text}"
    );
    let archive_fixture = root.join("gta3.img");
    fs::write(&archive_fixture, b"VER2").expect("write archive fixture");
    let inspected_archive = run_failing_with_env(
        &root,
        &["asset", "inspect", &archive_fixture.display().to_string()],
        &env,
    );
    let inspected_archive_text = format!(
        "{}{}",
        String::from_utf8_lossy(&inspected_archive.stdout),
        String::from_utf8_lossy(&inspected_archive.stderr)
    );
    assert!(
        inspected_archive_text
            .contains("no loaded package enables a reader for this archive"),
        "package-less asset inspection reports the missing package capability: {inspected_archive_text}"
    );
    let special_k_local = run_failing_with_env(
        &root,
        &["sk", "local", "status", "--game", &game.display().to_string()],
        &env,
    );
    let special_k_local_text = format!(
        "{}{}",
        String::from_utf8_lossy(&special_k_local.stdout),
        String::from_utf8_lossy(&special_k_local.stderr)
    );
    assert!(
        special_k_local_text
            .contains("no loaded package says how Special K is installed"),
        "package-less Special K local status reports the missing package capability: {special_k_local_text}"
    );
    let special_k_root = root.join("special-k");
    fs::create_dir_all(&special_k_root).expect("create Special K fixture root");
    let special_k_status = run_failing_with_env(
        &root,
        &[
            "sk",
            "status",
            "--root",
            &special_k_root.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let special_k_status_text = format!(
        "{}{}",
        String::from_utf8_lossy(&special_k_status.stdout),
        String::from_utf8_lossy(&special_k_status.stderr)
    );
    assert!(
        special_k_status_text.contains("no loaded package enables the Special K plugin"),
        "package-less Special K status reports the missing package capability: {special_k_status_text}"
    );
    let modloader_prune = run_failing_with_env(
        &root,
        &["modloader", "prune", "--dry-run", "--game", &game.display().to_string()],
        &env,
    );
    let modloader_prune_text = format!(
        "{}{}",
        String::from_utf8_lossy(&modloader_prune.stdout),
        String::from_utf8_lossy(&modloader_prune.stderr)
    );
    assert!(
        modloader_prune_text.contains("runtime is not declared by the loaded game package"),
        "package-less ModLoader config operations report the missing package runtime: {modloader_prune_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn copy_directory_tree(source: &std::path::Path, target: &std::path::Path)
{
    fs::create_dir_all(target).expect("create copied directory");
    for entry in fs::read_dir(source).expect("list source directory")
    {
        let entry = entry.expect("read source entry");
        let destination = target.join(entry.file_name());
        if entry.file_type().expect("source entry type").is_dir()
        {
            copy_directory_tree(&entry.path(), &destination);
        }
        else
        {
            fs::copy(entry.path(), destination).expect("copy fixture file");
        }
    }
}

#[test]
fn removing_each_bundled_adapter_package_removes_its_game_recognition()
{
    let cases = [
        ("gta-sa", "gta_sa.exe", "gta-sa"),
        ("gta-iv", "GTAIV.exe", "gta-iv"),
        ("gta-v", "GTA5.exe", "gta-v"),
        ("saints-row-2", "SR2_pc.exe", "saints-row-2"),
        ("saints-row-3", "SaintsRowTheThird.exe", "saints-row-3"),
        ("saints-row-3-remastered", "SRTTR.exe", "saints-row-3-remastered"),
    ];
    let root = temp_root("package-removal-matrix");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let packages = root.join("packages");
    copy_directory_tree(&source, &packages);
    let games_root = root.join("games");
    for (index, (_package, executable, _game_id)) in cases.iter().enumerate()
    {
        let folder = games_root.join(format!("game-{index}"));
        fs::create_dir_all(&folder).expect("create game folder");
        fs::write(folder.join(executable), b"exe").expect("write game executable");
    }
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let games_arg = games_root.display().to_string();
    let discovered_ids = |stdout: &[u8]| {
        let entries: Vec<serde_json::Value> =
            serde_json::from_slice(stdout).expect("parse games json");
        return entries
            .into_iter()
            .filter_map(|entry| {
                entry
                    .pointer("/adapter")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| entry.pointer("/game").and_then(serde_json::Value::as_str))
                    .map(str::to_string)
            })
            .collect::<Vec<_>>();
    };
    let full = run_with_env(
        &root,
        &["games", "--roots", &games_arg, "--json"],
        &env,
    );
    let full_ids = discovered_ids(&full.stdout);
    for (_package, _executable, game_id) in cases
    {
        assert!(
            full_ids.iter().any(|found| found == game_id),
            "with every package present `{game_id}` is discovered: {full_ids:?}"
        );
    }
    for (package, _executable, game_id) in cases
    {
        let disabled = root.join(format!("removed-{package}"));
        fs::rename(packages.join(package), &disabled).expect("remove package from root");
        let listing = run_with_env(
            &root,
            &["games", "--roots", &games_arg, "--json"],
            &env,
        );
        let ids = discovered_ids(&listing.stdout);
        assert!(
            !ids.iter().any(|found| found == game_id),
            "removing `{package}` removes `{game_id}` detection instead of leaving compiled fallback: {ids:?}"
        );
        assert_eq!(
            ids.len().saturating_add(1),
            full_ids.len(),
            "removing `{package}` removes exactly its game from discovery: {ids:?}"
        );
        fs::rename(&disabled, packages.join(package)).expect("restore package to root");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn removing_gta_sa_package_leaves_no_compiled_save_or_archive_support()
{
    let root = temp_root("gta-sa-package-removal");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let packages = root.join("packages");
    copy_directory_tree(&source, &packages);
    fs::rename(packages.join("gta-sa"), root.join("held-gta-sa"))
        .expect("remove the gta-sa package while other packages stay loaded");
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let save_fixture = root.join("progress_fixture.b");
    fs::copy(source.join("gta-sa").join("fixtures").join("progress_fixture.b"), &save_fixture)
        .expect("copy save fixture");
    let inspected_save = run_failing_with_env(
        &root,
        &["saves", "inspect", &save_fixture.display().to_string()],
        &env,
    );
    let inspected_save_text = format!(
        "{}{}",
        String::from_utf8_lossy(&inspected_save.stdout),
        String::from_utf8_lossy(&inspected_save.stderr)
    );
    assert!(
        inspected_save_text.contains("no loaded game package knows a save with the name and size of"),
        "removing the gta-sa package removes compiled save support even while other packages load: {inspected_save_text}"
    );
    let archive_fixture = root.join("gta3.img");
    fs::write(&archive_fixture, b"VER2").expect("write archive fixture");
    let inspected_archive = run_failing_with_env(
        &root,
        &["asset", "inspect", &archive_fixture.display().to_string()],
        &env,
    );
    let inspected_archive_text = format!(
        "{}{}",
        String::from_utf8_lossy(&inspected_archive.stdout),
        String::from_utf8_lossy(&inspected_archive.stderr)
    );
    assert!(
        inspected_archive_text
            .contains("no loaded package with a reader for this archive recognises"),
        "removing the gta-sa package removes compiled archive support even while other packages load: {inspected_archive_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn removing_component_recognition_package_drops_compiled_component_detection()
{
    let root = temp_root("no-component-rules");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let packages = root.join("packages");
    copy_directory_tree(&source, &packages);
    fs::rename(
        packages.join("component-recognition"),
        root.join("held-component-recognition"),
    )
    .expect("remove component recognition package");
    let game = root.join("ComponentGta");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write game executable");
    fs::create_dir_all(game.join("modloader")).expect("create loader folder");
    fs::write(game.join("RootThing.asi"), b"asi").expect("write root ASI fixture");
    let payload = root.join("payload.zip");
    write_zip(
        &payload,
        &[
            ("Thing.asi", b"asi"),
            ("script.cs", b"cs"),
            ("plugin.cleo", b"cleo"),
            ("modloader/Thing.txt", b"txt"),
        ],
    );
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let analyzed = run_with_env(
        &root,
        &[
            "analyze",
            &payload.display().to_string(),
            "--game",
            &game.display().to_string(),
        ],
        &env,
    );
    let analyzed_text = String::from_utf8_lossy(&analyzed.stdout);
    assert!(
        analyzed_text.contains("component_paths:\n  none")
            && analyzed_text.contains("install candidates:\n  none detected"),
        "removing component-recognition removes all component detection instead of leaving compiled detectors: {analyzed_text}"
    );
    let adopted = run_with_env(
        &root,
        &["adopt", "--game", &game.display().to_string()],
        &env,
    );
    let adopted_text = String::from_utf8_lossy(&adopted.stdout);
    assert!(
        adopted_text.contains("root plugins (unmanaged): 0")
            && !adopted_text.contains("RootThing.asi"),
        "root ASI inventory follows component rules instead of a compiled extension: {adopted_text}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn removing_shared_policy_packages_reports_missing_dependencies()
{
    let root = temp_root("shared-package-removal");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let packages = root.join("packages");
    copy_directory_tree(&source, &packages);
    let games_root = root.join("games");
    let game = games_root.join("SharedGta");
    fs::create_dir_all(&game).expect("create game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write game executable");
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json");
    let config_arg = config_arg.display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let games_arg = games_root.display().to_string();
    let full = run_with_env(&root, &["games", "--roots", &games_arg, "--json"], &env);
    let full: serde_json::Value = serde_json::from_slice(&full.stdout).expect("parse games json");
    assert_eq!(full.as_array().map(Vec::len), Some(1), "{full}");
    for shared in ["runtime-loaders", "readme-runtimes"] {
        let held = root.join(format!("held-{shared}"));
        fs::rename(packages.join(shared), &held).expect("remove shared policy package");
        let listing = run_with_env(&root, &["packages", "--json"], &env);
        let listing: serde_json::Value =
            serde_json::from_slice(&listing.stdout).expect("parse packages json");
        let adapter = listing
            .as_array()
            .and_then(|entries| {
                entries
                    .iter()
                    .find(|entry| entry.pointer("/id").and_then(serde_json::Value::as_str) == Some("gta-sa"))
            })
            .expect("gta-sa package listed");
        assert_eq!(
            adapter.pointer("/status").and_then(serde_json::Value::as_str),
            Some("rejected"),
            "removing `{shared}` rejects its dependent adapter package: {adapter}"
        );
        assert!(
            adapter
                .pointer("/reason")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|reason| reason.contains(shared)),
            "the rejection names the missing shared dependency: {adapter}"
        );
        let games = run_with_env(&root, &["games", "--roots", &games_arg, "--json"], &env);
        let games: serde_json::Value = serde_json::from_slice(&games.stdout).expect("parse games json");
        let (problems, found): (Vec<_>, Vec<_>) = games.as_array().expect("a list").iter().partition(|entry| {
            return entry.pointer("/kind").and_then(serde_json::Value::as_str) == Some("package-problem");
        });
        assert!(found.is_empty(), "without `{shared}` nothing recognizes the game: {found:?}");
        assert!(
            problems.iter().any(|problem| return problem.pointer("/package") == Some(&serde_json::json!("gta-sa"))),
            "the list says which package is refused: {problems:?}"
        );
        fs::rename(&held, packages.join(shared)).expect("restore shared policy package");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}
