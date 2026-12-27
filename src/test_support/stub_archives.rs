//! An invented game that holds one archive, and whose package chooses how mod
//! files are deployed.
//!
//! Every path that places mod files (an install, a manual edit, a run, an
//! environment) must follow that choice, so its tests all deploy to this game.

use super::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::prelude::*;

const GAME: &str = "archive-game";
const PROFILE: &str = "p";

/// The mod file the stub plugins look for.
pub(crate) const SLOT_FILE: &str = "slot.bin";

/// A file of this size may be linked whatever its extension, unless a package
/// says files of that extension are always copied.
pub(crate) const LINKABLE_BYTES: usize = 1_048_576;

/// The game's archive, by its game-relative path.
pub(crate) const PACK: &str = "data/pack.img";

/// How the game deploys mod files.
#[derive(Clone, Copy)]
pub(crate) enum StubStrategy<'a>
{
    /// One of the host's own strategies, by id.
    BuiltIn(&'a str),
    /// A plugin that also reads the archive. It gives `accepted` to a request
    /// that contains `needle` and `refused` to any other.
    Plugin { needle: &'a str, accepted: &'a str, refused: &'a str },
}

/// Files are copied, and the archive is listed as [`pack`] writes it.
pub(crate) const COPIES_AND_LISTS: &str = r#"{"action":"copy","valid":true,"problems":[],"entries":[
    {"name":"first.bin","offset":16,"length":16},
    {"name":"slot.bin","offset":32,"length":16},
    {"name":"last.bin","offset":48,"length":16}]}"#;

/// `slot.bin` replaces the archive's entry of that name; the rest is copied.
pub(crate) const PUTS_SLOT_IN_PACK: StubStrategy<'static> = StubStrategy::Plugin {
    needle: SLOT_FILE,
    accepted: r#"{"action":"archive-replace","archive":"data/pack.img","entry":"slot.bin",
        "edits":[{"entry":"slot.bin","replaced":true}],
        "prefix_hex":"","segments":[
        {"kind":"source","offset":0,"length":32},
        {"kind":"payload","edit":0,"offset":0,"length":16},
        {"kind":"source","offset":48,"length":16}]}"#,
    refused: COPIES_AND_LISTS,
};

/// `slot.bin` is not deployed; the rest is copied.
pub(crate) const LEAVES_SLOT_OUT: StubStrategy<'static> = StubStrategy::Plugin {
    needle: SLOT_FILE,
    accepted: r#"{"action":"skip"}"#,
    refused: COPIES_AND_LISTS,
};

/// An archive of three 16-byte files behind a 16-byte header.
pub(crate) fn pack(slot: &[u8; 16]) -> Vec<u8>
{
    return [b"invented archive".as_slice(), b"first file bytes", slot, b"last file's data"].concat();
}

/// An install of the game, with its package loaded on this thread.
pub(crate) struct ArchiveGame
{
    folder: PathBuf,
    pub(crate) root: PathBuf,
    packages: Option<AddedPackages>,
}

impl ArchiveGame
{
    /// Install the game, holding `pack(b"the game's bytes")` at [`PACK`].
    pub(crate) fn install(name: &str, strategy: StubStrategy<'_>) -> Self
    {
        let folder = test_fixture_root(name);
        let root = folder.join("game");
        let mut game = Self { folder, root, packages: None };
        fs::create_dir_all(&game.root).fixture("create the game folder");
        fs::write(game.root.join(format!("{GAME}.exe")), b"stub").fixture("write the executable");
        write_under(&game.root, PACK, &pack(b"the game's bytes"));
        game.select(strategy);
        return game;
    }

    /// Load the package with another strategy, as an updated package has it.
    pub(crate) fn select(&mut self, strategy: StubStrategy<'_>)
    {
        self.packages = None;
        let (deployment, needle, accepted, refused) = match strategy
        {
            StubStrategy::BuiltIn(id) => (id, "", "{}", "{}"),
            StubStrategy::Plugin { needle, accepted, refused } => ("archive-deploy", needle, accepted, refused),
        };
        let deployment = format!("[deployment]\nstrategy = \"{deployment}\"\n");
        let (accepted, refused) = (one_line(accepted), one_line(refused));
        let stub = StubGame {
            id: GAME,
            operations: &["resolve_deployment", "archive_format"],
            needle,
            accepted: &accepted,
            refused: &refused,
            capabilities: &[
                ("deployment", deployment.as_str()),
                (
                    "strategies",
                    "[[strategy]]\nid = \"archive-deploy\"\nconcern = \"deployment\"\nplugin = \"archive-game.stub\"\n",
                ),
                (
                    "infrastructure",
                    "[[runtime]]\nname = \"Loader\"\nasi = \"loader.asi\"\nfolder = \"modloader\"\nkind = \"loader\"\ncapabilities = [\"folder-priorities\"]\nconfig_file = \"modloader.ini\"\nlog_file = \"modloader.log\"\ninfrastructure_files = []\n\n[runtime.profiles]\ndefault = \"Default\"\nmanaged_prefix = \"SAMM_\"\nsection_prefix = \"Profiles.{profile}.\"\nrule_sections = [\"Priority\", \"IgnoreMods\", \"IgnoreFiles\"]\n",
                ),
            ],
        };
        let packages = self.folder.join("packages");
        stub.write(&packages);
        let declared = packages.join(GAME).join("plugins.toml");
        let text = fs::read_to_string(&declared).fixture("read the plugin declaration");
        fs::write(&declared, format!("{text}archive_extensions = [\"img\"]\n"))
            .fixture("declare the archive extension");
        self.packages = Some(AddedPackages::load(&packages));
    }

    pub(crate) fn pack_path(&self) -> PathBuf
    {
        return self.root.join(PACK);
    }

    pub(crate) fn pack_bytes(&self) -> Vec<u8>
    {
        return fs::read(self.pack_path()).fixture("read the game's archive");
    }

    /// Install the files, by path below `data/`, permanently.
    pub(crate) fn apply_install(&self, files: &[(&str, &[u8])]) -> Result<(), AppError>
    {
        let package = self.folder.join("package");
        for (path, bytes) in files
        {
            write_under(&package.join("payload"), path, bytes);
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

    /// Add a mod to the library and the profile, with files by path below
    /// `data/`. A mod added later loads later.
    pub(crate) fn add_mod(&self, id: &str, files: &[(&str, &[u8])])
    {
        for (path, bytes) in files
        {
            write_under(&self.library_file(id, ""), path, bytes);
        }
        let state = state_directory(&self.root);
        let config = state.join("mods").join(id).join("mod.json");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": id,
            "enabled": true,
            "source_root": state.join("library").join(id).join("source"),
            "install_roots": [{
                "source": "payload", "target": "data", "kind": "direct-managed",
                "enabled": true, "optional": false,
            }],
        });
        write_under(&state, &format!("mods/{id}/mod.json"), document.to_string().as_bytes());
        crate::workspace::add_mod_to_profile_json(&self.root, PROFILE, &config).fixture("add the mod to the profile");
    }

    /// Where the library keeps a file added with [`Self::add_mod`].
    pub(crate) fn library_file(&self, id: &str, path: &str) -> PathBuf
    {
        return state_directory(&self.root).join("library").join(id).join("source").join("payload").join(path);
    }

    /// The journals of every transaction so far.
    pub(crate) fn journals(&self) -> Vec<PathBuf>
    {
        let folder = state_directory(&self.root).join("journals");
        return collect_files_recursive(&folder)
            .unwrap_or_default()
            .into_iter()
            .filter(|file| return file.extension().is_some_and(|extension| return extension == "journal"))
            .collect();
    }

    /// The text of the only transaction's journal, and its path.
    pub(crate) fn only_journal(&self) -> (PathBuf, String)
    {
        let journals = self.journals();
        assert_eq!(journals.len(), 1, "{journals:?}");
        let journal = journals.into_iter().next().fixture("a journal");
        let text = fs::read_to_string(&journal).fixture("read the journal");
        return (journal, text);
    }

    /// Half-written files a deployment left beside the archive.
    pub(crate) fn leftovers(&self, root: &Path) -> Vec<PathBuf>
    {
        return collect_files_recursive(&root.join("data"))
            .unwrap_or_default()
            .into_iter()
            .filter(|file| return file.to_string_lossy().ends_with(".sa-tmp"))
            .collect();
    }

    pub(crate) fn remove(mut self)
    {
        self.packages = None;
        remove_fixture_tree(&self.folder);
    }
}

/// A stub module holds its answers in text literals, which end at a line break.
fn one_line(answer: &str) -> String
{
    return answer.lines().map(str::trim).collect();
}

fn write_under(folder: &Path, path: &str, bytes: &[u8])
{
    let file = folder.join(path);
    fs::create_dir_all(crate::reporting::containing_directory(&file)).fixture("create the folder");
    fs::write(&file, bytes).fixture("write the file");
}
