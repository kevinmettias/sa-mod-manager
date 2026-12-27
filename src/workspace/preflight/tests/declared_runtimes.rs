//! Tests for a runtime only an added package declares: the host checks and
//! lists it like the runtimes of the shipped games.

use super::*;
use crate::test_support::{AddedPackages, MadeUpGame, StubGame, remove_fixture_tree, test_fixture_root};

const RUNTIME: &str = r#"
[[runtime]]
name = "Script Hook"
asi = "ScriptHook.dll"
folder = "hooks"
kind = "script-hook"
"#;

#[test]
fn a_mod_for_a_declared_runtime_the_game_lacks_is_warned()
{
    let folder = test_fixture_root("preflight_declared_runtime");
    let game = StubGame {
        id: "hook-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("infrastructure", RUNTIME)],
    };
    let packages = folder.join("packages");
    game.write(&packages);
    let root = folder.join("game");
    game.install(&root);
    let _loaded = AddedPackages::load(&packages);

    let state = state_directory(&root);
    let source = state.join("library").join("speed").join("source");
    fs::create_dir_all(source.join("payload")).fixture("create the mod");
    fs::write(source.join("payload").join("speed.hook"), b"hook").fixture("write the mod");
    let config = state.join("mods").join("speed").join("mod.json");
    fs::create_dir_all(config.parent().fixture("config parent")).fixture("create the config folder");
    let mod_json = serde_json::json!({
        "version": 1, "id": "speed", "package": "x", "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": "hooks", "kind": "direct", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write the config");
    let profile = ProfileJson {
        name: "p".to_string(),
        mods: vec![ProfileModEntry {
            id: "speed".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write the profile");
    let warnings = || {
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        return outcome.warnings;
    };
    let listed = || {
        return crate::workspace::inspect_infrastructure(&root)
            .into_iter()
            .find(|item| return item.runtime_kind.as_deref() == Some("script-hook"))
            .map(|item| return (item.label, item.present))
            .fixture("the runtime is listed");
    };

    let before = warnings();
    assert!(
        before.iter().any(|line| {
            return line.contains("1 mod(s) install into hooks/ (e.g. speed)")
                && line.contains("Script Hook is not installed")
                && line.contains("ScriptHook.dll");
        }),
        "the runtime the mod needs is named: {before:?}"
    );
    assert_eq!(listed(), ("Script Hook".to_string(), false));

    fs::write(root.join("ScriptHook.dll"), b"hook").fixture("install the runtime");
    let after = warnings();
    assert!(!after.iter().any(|line| line.contains("Script Hook")), "an installed one is enough: {after:?}");
    assert_eq!(listed(), ("Script Hook".to_string(), true));
    remove_fixture_tree(&folder);
}

#[test]
fn a_plugin_where_the_installed_generation_never_looks_is_named()
{
    let game = MadeUpGame::with_script_host("preflight-script-host", "lua-one");
    game.add_mod("tool", "tool.luax", "lua/plugins");

    let warnings = preflight_profile(game.root(), "default", ForceMode::Unforced).fixture("preflight").warnings;

    assert!(
        warnings.iter().any(|line| return line.contains("profile-root-target default tool tool.luax lua`")),
        "{warnings:?}"
    );
}

#[test]
fn a_game_that_declares_no_loader_hears_of_none()
{
    let game = MadeUpGame::without_loaders("no-loader");
    game.add_mod("textures", "wall.dds", "textures");

    let outcome = preflight_profile(game.root(), "default", ForceMode::Unforced).fixture("preflight");
    let report = collect_doctor_report(game.root()).fixture("the doctor's report");

    let said = format!("{:?} {:?} {:?}", outcome.blockers, outcome.warnings, report.findings).to_lowercase();
    for word in ["cleo", "modloader", "mod loader"]
    {
        assert!(!said.contains(word), "`{word}` is not a word of this game: {said}");
    }
    assert!(!crate::workspace::offers_safe_fixes(game.root()));
}
