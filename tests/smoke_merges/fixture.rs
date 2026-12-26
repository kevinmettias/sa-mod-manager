//! A game whose package declares `semantic_merge` plugins, and two mods that write the same files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use crate::harness::{latest_journal, run_failing_with_env, run_with_env, temp_root};

/// A file the game already has and both mods replace.
pub const SHARED: &str = "data/shared.cfg";
/// A file only the two mods have.
pub const ADDED: &str = "data/added.cfg";
pub const STOCK_BYTES: &[u8] = b"stock\n";
pub const FIRST_BYTES: &[u8] = b"speed=1\n";
pub const SECOND_BYTES: &[u8] = b"color=2\n";
/// The joining plugin's result: every copy in load order.
pub const JOINED_BYTES: &[u8] = b"speed=1\ncolor=2\n";

/// The archive [`MergeFixture::put_files_into_an_archive`] writes: a header and
/// one entry, `any.cfg`.
pub const ARCHIVE: &str = "data/pack.img";
const ARCHIVE_HEADER: &[u8] = b"invented archive";
/// Every mod file becomes the archive's one entry, which is as long as [`JOINED_BYTES`].
const INTO_THE_ARCHIVE: &str = concat!(
    r#"{"action":"archive-replace","archive":"data/pack.img","entry":"any.cfg","valid":true,"problems":[],"#,
    r#""entries":[{"name":"any.cfg","offset":16,"length":16}],"edits":[{"entry":"any.cfg","replaced":true}],"#,
    r#""prefix_hex":"","segments":[{"kind":"source","offset":0,"length":16},"#,
    r#"{"kind":"payload","edit":0,"offset":0,"length":16}]}"#
);

/// The fixture's archive, holding `entry`.
pub fn archive_with(entry: &[u8]) -> Vec<u8>
{
    return [ARCHIVE_HEADER, entry].concat();
}

const ANSWER_START: &str = r#"{"merged":true,"notes":["joined"],"content_hex":""#;

/// What a fixture plugin answers.
#[derive(Clone, Copy)]
pub enum MergeAnswer
{
    /// The copies it was sent, one after the other.
    Joined,
    /// The same response to every request.
    Fixed(&'static str),
}

impl MergeAnswer
{
    pub fn module(self) -> Vec<u8>
    {
        let text = match self
        {
            Self::Joined => joining_module(),
            Self::Fixed(response) => fixed_module(response),
        };
        return wat::parse_str(text).expect("compile merge plugin");
    }
}

fn wat_text(text: &str) -> String
{
    return text.replace('"', "\\\"");
}

const ALLOCATOR: &str = r#"
    (memory (export "memory") 1)
    (global $next (mut i32) (i32.const 4096))
    (func (export "alloc") (param $len i32) (result i32)
        (local $ptr i32)
        (local.set $ptr (global.get $next))
        (global.set $next (i32.add (local.get $ptr) (local.get $len)))
        (local.get $ptr))"#;

fn fixed_module(response: &str) -> String
{
    return format!(
        r#"(module {ALLOCATOR}
            (data (i32.const 0) "{}")
            (func (export "run") (param i32 i32) (result i64) (i64.const {})))"#,
        wat_text(response),
        response.len()
    );
}

/// Copies the text after each `"content_hex":"` of the request into the
/// answer, so the result shows which copies were sent and in what order.
fn joining_module() -> String
{
    let field = r#""content_hex":""#;
    let field_len = field.len();
    let start_len = ANSWER_START.len();
    return format!(
        r#"(module {ALLOCATOR}
            (data (i32.const 0) "{field_text}")
            (data (i32.const 1024) "{start_text}")
            (func $is_field (param $at i32) (result i32)
                (local $i i32)
                (block $no
                    (loop $next_byte
                        (br_if $no (i32.ne
                            (i32.load8_u (local.get $i))
                            (i32.load8_u (i32.add (local.get $at) (local.get $i)))))
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br_if $next_byte (i32.lt_u (local.get $i) (i32.const {field_len})))
                        (return (i32.const 1))))
                (i32.const 0))
            (func (export "run") (param $at i32) (param $len i32) (result i64)
                (local $end i32) (local $out i32) (local $byte i32) (local $i i32)
                (local.set $end (i32.sub (i32.add (local.get $at) (local.get $len)) (i32.const {field_len})))
                (local.set $out (i32.const 32768))
                (loop $start
                    (i32.store8 (local.get $out) (i32.load8_u (i32.add (i32.const 1024) (local.get $i))))
                    (local.set $out (i32.add (local.get $out) (i32.const 1)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $start (i32.lt_u (local.get $i) (i32.const {start_len}))))
                (block $done
                    (loop $scan
                        (br_if $done (i32.ge_u (local.get $at) (local.get $end)))
                        (if (call $is_field (local.get $at))
                            (then
                                (local.set $at (i32.add (local.get $at) (i32.const {field_len})))
                                (block $copied
                                    (loop $copy
                                        (local.set $byte (i32.load8_u (local.get $at)))
                                        (br_if $copied (i32.eq (local.get $byte) (i32.const 34)))
                                        (i32.store8 (local.get $out) (local.get $byte))
                                        (local.set $out (i32.add (local.get $out) (i32.const 1)))
                                        (local.set $at (i32.add (local.get $at) (i32.const 1)))
                                        (br $copy))))
                            (else (local.set $at (i32.add (local.get $at) (i32.const 1)))))
                        (br $scan)))
                (i32.store8 (local.get $out) (i32.const 34))
                (i32.store8 (i32.add (local.get $out) (i32.const 1)) (i32.const 125))
                (i64.or
                    (i64.shl (i64.const 32768) (i64.const 32))
                    (i64.extend_i32_u (i32.sub (i32.add (local.get $out) (i32.const 2)) (i32.const 32768))))))"#,
        field_text = wat_text(field),
        start_text = wat_text(ANSWER_START),
    );
}

/// The `plugins.toml` declaration of one merge plugin.
pub fn plugin_declaration(id: &str) -> String
{
    return format!(
        "[[plugin]]\nid = \"{id}\"\nmodule = \"plugins/{id}.wasm\"\ncontract = \"1.0\"\noperations = [\"semantic_merge\"]\n\n"
    );
}

/// The fixture package's manifest. `capabilities` names the files it has
/// beside the ones every fixture writes.
fn package_manifest(capabilities: &str) -> String
{
    return format!(
        "id = \"merge-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"merge-game\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"launch\", \"plugins\"{capabilities}]\ndepends = []\n"
    );
}

pub struct MergeFixture
{
    pub root: PathBuf,
    pub game: PathBuf,
    package: PathBuf,
}

impl MergeFixture
{
    /// A game with the plugins given, the mods `first` and `second` that both
    /// write [`SHARED`] and [`ADDED`], and a `default` profile loading them in
    /// that order.
    pub fn new(name: &str, plugins: &[(&str, MergeAnswer)]) -> Self
    {
        let root = temp_root(name);
        let game = root.join("MergeGame");
        let package = root.join("packages").join("merge-game");
        fs::create_dir_all(game.join("data")).expect("create game folder");
        fs::create_dir_all(package.join("plugins")).expect("create package folder");
        fs::write(game.join("MergeGame.exe"), b"exe").expect("write game executable");
        fs::write(game.join(SHARED), STOCK_BYTES).expect("write stock file");
        let mut declarations = String::new();
        for (id, _) in plugins
        {
            declarations.push_str(&plugin_declaration(id));
        }
        let manifest = package_manifest("");
        let package_files = [
            ("package.toml", manifest.as_str()),
            ("launch.toml", "[launch]\nstrategy = \"exe\"\ndirect_programs = [\"MergeGame.exe\"]\n"),
            (
                "discovery.toml",
                "[discovery]\nexecutables = [\"MergeGame.exe\"]\nloaders = [\"d3d9.dll\"]\n",
            ),
            (
                "variants.toml",
                "[[variant]]\nid = \"merge-classic\"\ndisplay_name = \"Merge Classic\"\nexecutables = [\"MergeGame.exe\"]\n",
            ),
            ("game.toml", "[game]\nname = \"Merge Game\"\n"),
            ("placement.toml", "[destinations]\n\"direct-managed\" = \"mods/{package}\"\n"),
            ("plugins.toml", declarations.as_str()),
        ];
        for (file, text) in package_files
        {
            fs::write(package.join(file), text).expect("write package file");
        }
        let fixture = Self { root, game, package };
        for (id, answer) in plugins
        {
            fixture.write_plugin(id, *answer);
        }
        fixture.succeed(&["init"]);
        fixture.write_mod("first", &[(SHARED, FIRST_BYTES), (ADDED, FIRST_BYTES)]);
        fixture.write_mod("second", &[(SHARED, SECOND_BYTES), (ADDED, SECOND_BYTES)]);
        fixture.write_profile(serde_json::json!({}));
        return fixture;
    }

    /// Write, or replace, one declared plugin's module.
    pub fn write_plugin(&self, id: &str, answer: MergeAnswer)
    {
        fs::write(self.package.join("plugins").join(format!("{id}.wasm")), answer.module()).expect("write merge plugin");
    }

    /// Let a conflict plugin that always gives `answer` decide the profile's conflicts.
    pub fn select_conflict_strategy(&self, answer: &'static str)
    {
        const PLUGIN: &str = "merge-game.conflicts";
        self.write_plugin(PLUGIN, MergeAnswer::Fixed(answer));
        let plugins = self.package.join("plugins.toml");
        let declared = fs::read_to_string(&plugins).expect("read plugin declarations");
        let conflicts = plugin_declaration(PLUGIN).replace("semantic_merge", "resolve_conflicts");
        fs::write(plugins, format!("{declared}{conflicts}")).expect("declare the conflict plugin");
        fs::write(self.package.join("conflicts.toml"), "[conflicts]\nstrategy = \"merge-conflicts\"\n")
            .expect("select the conflict strategy");
        fs::write(
            self.package.join("strategies.toml"),
            format!("[[strategy]]\nid = \"merge-conflicts\"\nconcern = \"conflicts\"\nplugin = \"{PLUGIN}\"\n"),
        )
        .expect("declare the conflict strategy");
        self.write_manifest(r#", "strategies", "conflicts""#);
    }

    /// Let a deployment plugin that always gives `answer` decide where each file goes.
    pub fn select_deployment_strategy(&self, answer: &'static str)
    {
        const PLUGIN: &str = "merge-game.deployment";
        self.write_plugin(PLUGIN, MergeAnswer::Fixed(answer));
        let plugins = self.package.join("plugins.toml");
        let declared = fs::read_to_string(&plugins).expect("read plugin declarations");
        let deployment = plugin_declaration(PLUGIN).replace("semantic_merge", "resolve_deployment");
        fs::write(plugins, format!("{declared}{deployment}")).expect("declare the deployment plugin");
        fs::write(self.package.join("deployment.toml"), "[deployment]\nstrategy = \"merge-deployment\"\n")
            .expect("select the deployment strategy");
        fs::write(
            self.package.join("strategies.toml"),
            format!("[[strategy]]\nid = \"merge-deployment\"\nconcern = \"deployment\"\nplugin = \"{PLUGIN}\"\n"),
        )
        .expect("declare the deployment strategy");
        self.write_manifest(r#", "strategies", "deployment""#);
    }

    /// Give the game an archive, and let a plugin that can rewrite it send
    /// every mod file there.
    pub fn put_files_into_an_archive(&self)
    {
        self.select_deployment_strategy(INTO_THE_ARCHIVE);
        let plugins = self.package.join("plugins.toml");
        let declared = fs::read_to_string(&plugins).expect("read plugin declarations");
        let both = declared.replace(
            "operations = [\"resolve_deployment\"]\n",
            "operations = [\"resolve_deployment\", \"archive_format\"]\narchive_extensions = [\"img\"]\n",
        );
        assert_ne!(both, declared, "the deployment plugin is declared");
        fs::write(plugins, both).expect("let the deployment plugin rewrite archives");
        fs::write(self.game.join(ARCHIVE), archive_with(b"the game's bytes")).expect("write the archive");
    }

    /// Declare a folder of the game tree as the player's own data.
    pub fn declare_player_folder(&self, folder: &str)
    {
        fs::write(
            self.package.join("saves.toml"),
            format!("[saves]\ngame_tree_user_data_folders = [\"{folder}\"]\n"),
        )
        .expect("write save rules");
        self.write_manifest(r#", "saves""#);
    }

    fn write_manifest(&self, capabilities: &str)
    {
        fs::write(self.package.join("package.toml"), package_manifest(capabilities)).expect("write package manifest");
    }

    pub fn write_mod(&self, id: &str, files: &[(&str, &[u8])])
    {
        write_library_mod(&self.game, id, files);
    }

    /// The `default` profile, with `extra` added to it.
    pub fn write_profile(&self, extra: serde_json::Value)
    {
        write_two_mod_default_profile(&self.game, extra);
    }

    /// Run a manager command that must succeed.
    pub fn succeed(&self, args: &[&str]) -> Output
    {
        return self.with_command(args, |args, env| return run_with_env(&self.root, args, env));
    }

    /// Run a manager command that must be refused; returns everything it said.
    pub fn refuse(&self, args: &[&str]) -> String
    {
        let output = self.with_command(args, |args, env| return run_failing_with_env(&self.root, args, env));
        return format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    pub fn json(&self, args: &[&str]) -> serde_json::Value
    {
        let output = self.succeed(args);
        return serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
            panic!("{args:?} printed no JSON ({err}): {}", String::from_utf8_lossy(&output.stdout));
        });
    }

    fn with_command<T>(&self, args: &[&str], command: impl Fn(&[&str], &[(&str, &str)]) -> T) -> T
    {
        let game = self.game.display().to_string();
        let packages = self.root.join("packages").display().to_string();
        let config = self.root.join("manager-config.json").display().to_string();
        let mut args = args.to_vec();
        args.extend(["--game", game.as_str()]);
        return command(
            &args,
            &[
                ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()),
                ("SA_MOD_MANAGER_CONFIG", config.as_str()),
            ],
        );
    }

    /// Undo the latest run.
    pub fn clean_up_run(&self)
    {
        let journal = latest_journal(&self.game).display().to_string();
        self.succeed(&["cleanup-run", &journal]);
    }

    pub fn game_file(&self, path: &str) -> Vec<u8>
    {
        return read(&self.game.join(path));
    }

    /// A file of the built `default` environment.
    pub fn environment_file(&self, path: &str) -> Vec<u8>
    {
        return read(&environment_root(&self.game).join(path));
    }

    pub fn remove(self)
    {
        fs::remove_dir_all(&self.root).expect("remove fixture");
    }
}

pub fn environment_root(game: &Path) -> PathBuf
{
    return game.join(".sa-mod-manager").join("deployments").join("default").join("root");
}

pub fn read(path: &Path) -> Vec<u8>
{
    return fs::read(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
}

/// An imported mod that installs its whole source over the game folder.
pub fn write_library_mod(game: &Path, id: &str, files: &[(&str, &[u8])])
{
    let state = game.join(".sa-mod-manager");
    let source = state.join("library").join(id).join("source");
    for (path, bytes) in files
    {
        let file = source.join(path);
        fs::create_dir_all(file.parent().expect("a mod file has a folder")).expect("create mod folder");
        fs::write(file, bytes).expect("write mod file");
    }
    let config = state.join("mods").join(id);
    fs::create_dir_all(&config).expect("create mod config folder");
    let document = serde_json::json!({
        "version": 1,
        "id": id,
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{
            "source": ".",
            "target": ".",
            "kind": "direct",
            "enabled": true,
            "optional": false
        }]
    });
    fs::write(
        config.join("mod.json"),
        serde_json::to_string_pretty(&document).expect("serialize mod"),
    )
    .expect("write mod config");
}

/// Profile entries for these mods, in this order.
pub fn profile_entries(game: &Path, ids: &[&str]) -> Vec<serde_json::Value>
{
    let configs = game.join(".sa-mod-manager").join("mods");
    return ids
        .iter()
        .enumerate()
        .map(|(position, id)| {
            return serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": position,
                "config": configs.join(id).join("mod.json").display().to_string(),
            });
        })
        .collect();
}

/// `first`, then `second`, with `extra`'s fields added to the profile.
pub fn write_two_mod_default_profile(game: &Path, extra: serde_json::Value)
{
    let state = game.join(".sa-mod-manager");
    let mods = profile_entries(game, &["first", "second"]);
    let mut document = serde_json::json!({
        "version": 1,
        "name": "default",
        "game_root": game.display().to_string(),
        "mods": mods,
    });
    let fields = document.as_object_mut().expect("a profile is an object");
    fields.extend(extra.as_object().expect("extra profile fields are an object").clone());
    fs::create_dir_all(state.join("profiles")).expect("create profiles folder");
    fs::write(
        state.join("profiles").join("default.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
}
