//! An invented game whose saves are named by a package plugin, with a save in
//! its save folder and a mod library.
//!
//! What a launch, an install and a view do when that plugin fails is tested on
//! this game, so its Documents folder is the fixture's and never the real one.

use super::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::prelude::*;
use crate::workspace::DocumentsAt;

const GAME: &str = "save-game";
const PROFILE: &str = "p";

/// The one file the plugin is asked about first.
pub(crate) const SAVE_FILE: &str = "career.dat";

/// An install of the game, with its package loaded on this thread.
pub(crate) struct SaveGame
{
    folder: PathBuf,
    pub(crate) root: PathBuf,
    documents: Option<DocumentsAt>,
    packages: Option<AddedPackages>,
}

impl SaveGame
{
    /// Install the game. Its save plugin gives `about_save` to a request that
    /// names [`SAVE_FILE`], and `otherwise` to any other. It has saved once.
    pub(crate) fn install(name: &str, about_save: &str, otherwise: &str) -> Self
    {
        let folder = test_fixture_root(name);
        let root = folder.join("game");
        let stub = StubGame {
            id: GAME,
            operations: &["resolve_saves"],
            needle: "\"name\":\"career.dat\"",
            accepted: about_save,
            refused: otherwise,
            capabilities: &[
                ("launch", "[launch]\nstrategy = \"exe\"\ndirect_programs = [\"save-game.exe\"]\n"),
                ("saves", "[saves]\nstrategy = \"career-saves\"\ndocuments_folders = [[\"Save Game\"]]\n"),
                (
                    "strategies",
                    "[[strategy]]\nid = \"career-saves\"\nconcern = \"saves\"\nplugin = \"save-game.stub\"\n",
                ),
            ],
        };
        let packages = folder.join("packages");
        stub.write(&packages);
        stub.install(&root);
        let game = Self {
            root,
            documents: Some(DocumentsAt::folder(folder.join("documents"))),
            packages: Some(AddedPackages::load(&packages)),
            folder,
        };
        fs::create_dir_all(game.live_saves()).fixture("create the save folder");
        fs::write(game.live_saves().join(SAVE_FILE), b"the career").fixture("write the save");
        let profile = ProfileJson { name: PROFILE.to_string(), ..Default::default() };
        crate::workspace::write_profile_json(&game.root, &profile).fixture("write the profile");
        crate::workspace::set_active_profile(&game.root, PROFILE).fixture("select the profile");
        return game;
    }

    pub(crate) fn live_saves(&self) -> PathBuf
    {
        return self.folder.join("documents").join("Save Game");
    }

    /// The module the save plugin runs from.
    pub(crate) fn plugin_module(&self) -> PathBuf
    {
        return self.folder.join("packages").join(GAME).join("plugin.wasm");
    }

    /// Add a mod to the profile that puts `files` in the game's `data` folder.
    pub(crate) fn add_mod(&self, id: &str, files: &[&str])
    {
        let state = state_directory(&self.root);
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("create the mod");
        for name in files
        {
            fs::write(source.join("payload").join(name), name).fixture("write a mod file");
        }
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create the config folder");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": id, "enabled": true, "source_root": source,
            "install_roots": [{
                "source": "payload", "target": "data", "kind": "direct-managed",
                "enabled": true, "optional": false,
            }],
        });
        fs::write(&config, document.to_string()).fixture("write the config");
        crate::workspace::add_mod_to_profile_json(&self.root, PROFILE, &config).fixture("add the mod");
    }

    /// Install a package folder holding `files` permanently.
    pub(crate) fn apply_install(&self, files: &[&str]) -> Result<(), AppError>
    {
        let package = self.folder.join("package");
        fs::create_dir_all(package.join("payload")).fixture("create the package");
        for name in files
        {
            fs::write(package.join("payload").join(name), name).fixture("write a package file");
        }
        let plan = InstallPlan {
            package_id: "installed-mod".to_string(),
            package: package.clone(),
            game_root: self.root.clone(),
            profile: PROFILE.to_string(),
            operations: vec![InstallOperation {
                source_root: "payload".to_string(),
                target_kind: TargetKind::DIRECT_MANAGED,
                target_root: self.root.join("data"),
                file_count: files.len(),
                total_bytes: 0,
                notes: Vec::new(),
                optional: false,
            }],
            skipped_options: Vec::new(),
            included_options: Vec::new(),
            warnings: Vec::new(),
            selection_warnings: Vec::new(),
        };
        return crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]);
    }

    /// The files deployed to the game's `data` folder.
    pub(crate) fn deployed(&self) -> Vec<String>
    {
        return collect_files_recursive(&self.root.join("data"))
            .unwrap_or_default()
            .iter()
            .filter_map(|file| return file.file_name().map(|name| return name.to_string_lossy().to_string()))
            .collect();
    }

    pub(crate) fn remove(mut self)
    {
        self.packages = None;
        self.documents = None;
        remove_fixture_tree(&self.folder);
    }
}
