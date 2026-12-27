//! Installed games whose packages declare loaders with names and numbers no
//! shipped package uses, so a test sees which of them the program takes from
//! the package.

use super::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::prelude::*;

/// A loader that orders folders by priority and keeps named profiles.
const CRATE_LOADER: &str = r#"
[[runtime]]
name = "Crate Loader"
asi = "crates.dll"
folder = "crates"
kind = "crate-loader"
capabilities = ["folder-priorities"]
config_file = "crates.ini"

[runtime.priorities]
default = 20
limit = 40

[runtime.profiles]
default = "Main"
managed_prefix = "OWN_"
section_prefix = "{profile}/"
rule_sections = ["Order"]
launch_argument = "-crates"
exclusive_arguments = ["-plain"]
"#;

/// Answers every question about the config of `CRATE_LOADER`, for a profile
/// that puts `alpha` below `zulu`.
const CRATE_ANSWERS: &str = r#"{"name": "OWN_default", "profile": "Main", "limit": 40, "rendered": "[OWN_default/Order]\nalpha = 1\nzulu = 40\n", "text": "", "sections": [{"name": "OWN_default/Order", "entries": []}], "priorities": {"default": 20, "by_folder": {"alpha": 1, "zulu": 40}}}"#;

/// A rule that wants `alpha` above `zulu`, about no game in particular.
const CRATE_RULES: &str = r#"{"rules": [{"id": "alpha-above-zulu", "kind": "priority_above", "when": ["alpha", "zulu"], "above": "alpha", "below": "zulu", "severity": "warning", "message": "alpha replaces files of zulu", "fix": {"kind": "priority_above", "above": "alpha", "below": "zulu"}}]}"#;

/// A script runtime of two generations that load plugins from different folders.
const SCRIPT_HOST: &str = r#"
[[runtime]]
name = "Lua host"
asi = "lua.asi"
folder = "lua"
kind = "lua"
capabilities = ["script-inventory"]
plugins_folder = "plugins"
modules_folder = "modules"
plugin_extension = "luax"
supported_game_versions = "1.2 or later"
destinations = { plugins = "lua-plugins" }

[[runtime.generation]]
id = "lua-one"
label = "Lua 1"
plugins_destination = "lua-root"
legacy = true

[[runtime.generation]]
id = "lua-two"
label = "Lua 2"
markers = ["two.cfg"]
"#;

const SCRIPT_HOST_PLACEMENT: &str = "[destinations]\n\"lua-plugins\" = \"lua/plugins\"\n\"lua-root\" = \"lua\"\n";

/// One made-up game, removed with the value.
pub(crate) struct MadeUpGame
{
    folder: PathBuf,
    root: PathBuf,
    loaded: Option<AddedPackages>,
}

impl MadeUpGame
{
    /// A game with a folder loader and one catalog rule. Its plugin answers only
    /// a request that carries the loader's own numbers.
    pub(crate) fn with_crate_loader(name: &str) -> Self
    {
        return Self::installed(name, &StubGame {
            id: "crate-game",
            operations: &["modloader_ini"],
            needle: r#""priority_limit":40"#,
            accepted: CRATE_ANSWERS,
            refused: "{}",
            capabilities: &[("infrastructure", CRATE_LOADER), ("compatibility-rules", CRATE_RULES)],
        });
    }

    /// A game with a script runtime whose plugin finds `generation` once it is
    /// told the markers the package declares.
    pub(crate) fn with_script_host(name: &str, generation: &str) -> Self
    {
        return Self::installed(name, &StubGame {
            id: "lua-game",
            operations: &["cleo_runtime"],
            needle: r#""lua-two_markers":["two.cfg"]"#,
            accepted: &format!("{{\"runtime\": \"{generation}\"}}"),
            refused: "{\"runtime\": \"absent\"}",
            capabilities: &[("infrastructure", SCRIPT_HOST), ("placement", SCRIPT_HOST_PLACEMENT)],
        });
    }

    /// A game whose package declares no loader, script runtime or rule.
    pub(crate) fn without_loaders(name: &str) -> Self
    {
        return Self::installed(name, &StubGame {
            id: "plain-game",
            operations: &["propose_operations"],
            needle: "",
            accepted: "{}",
            refused: "{}",
            capabilities: &[],
        });
    }

    fn installed(name: &str, game: &StubGame<'_>) -> Self
    {
        let folder = test_fixture_root(name);
        let packages = folder.join("packages");
        game.write(&packages);
        let root = folder.join("game");
        game.install(&root);
        let loaded = Some(AddedPackages::load(&packages));
        return Self { folder, root, loaded };
    }

    pub(crate) fn root(&self) -> &Path
    {
        return &self.root;
    }

    /// Add a mod of one file to the default profile, installed into `target`.
    pub(crate) fn add_mod(&self, id: &str, file: &str, target: &str)
    {
        ensure_state(&self.root).fixture("create the manager's state");
        let state = state_directory(&self.root);
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(&source).fixture("create the mod");
        fs::write(source.join(file), id).fixture("write the mod");
        let folder = state.join("mods").join(id);
        fs::create_dir_all(&folder).fixture("create the mod's settings");
        let config = folder.join("mod.json");
        let settings = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source, "enabled": true,
            "install_roots": [{"source": file, "target": target, "kind": "direct_managed", "enabled": true, "optional": false}],
        });
        fs::write(&config, settings.to_string()).fixture("write the mod's settings");
        add_mod_to_profile_json(&self.root, "default", &config).fixture("add the mod");
    }
}

impl Drop for MadeUpGame
{
    fn drop(&mut self)
    {
        self.loaded = None;
        remove_fixture_tree(&self.folder);
    }
}
