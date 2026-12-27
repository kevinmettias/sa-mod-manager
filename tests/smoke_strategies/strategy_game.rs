//! A fixture game whose package selects strategies executed by stub plugins, and two mods writing one file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use serde_json::Value;
use super::harness::{journal_created, run_failing_with_env, run_with_env, temp_root, write_mod_config};

/// The file both mods provide.
pub const SHARED_TARGET: &str = "data/shared.cfg";
/// The fixture's profile.
pub const PROFILE: &str = "strategies";
/// `alpha` loads before `zeta`, so the user's own order gives `zeta` the file.
const LOAD_ORDER: [(&str, i32); 2] = [("alpha", 100), ("zeta", 200)];

/// What the package selects and what its plugins answer.
#[derive(Clone, Copy, Default)]
pub struct Strategies<'a>
{
    /// The load-order plugin's answer; `None` selects no load-order strategy.
    pub order: Option<&'a str>,
    /// The conflict plugin's answer; `None` selects the built-in `path`.
    pub conflicts: Option<&'a str>,
    /// The deployment plugin's answer for every file; `None` selects no
    /// deployment strategy.
    pub deployment: Option<&'a str>,
    /// What a plugin that checks deployment plans answers; `None` declares none.
    pub verdict: Option<&'a str>,
    /// Whether the game runs ModLoader and each mod installs a folder of its
    /// own there instead of the shared file.
    pub has_loader: bool,
}

pub struct StrategyGame
{
    pub root: PathBuf,
    package: PathBuf,
    packages: String,
    config: String,
    game: String,
}

impl StrategyGame
{
    pub fn new(name: &str, strategies: Strategies<'_>, winners: &Value) -> Self
    {
        let base = temp_root(name);
        let root = base.join("game");
        fs::create_dir_all(root.join("data")).expect("create game folder");
        fs::write(root.join("StrategySeventh.exe"), b"exe").expect("write game executable");
        if strategies.has_loader
        {
            fs::create_dir_all(root.join("modloader")).expect("create loader folder");
            fs::write(root.join("modloader.asi"), b"asi").expect("write loader");
        }
        let mut packages = vec![base.join("packages")];
        if strategies.has_loader
        {
            // The shipped packages say which folders ModLoader sandboxes and
            // carry the plugin that edits its ini.
            packages.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("packages"));
        }
        let packages = std::env::join_paths(packages).expect("package roots fit one variable");
        let fixture = Self {
            package: base.join("packages").join("strategy-seventh"),
            packages: packages.into_string().expect("the package roots are Unicode"),
            config: base.join("manager-config.json").display().to_string(),
            game: root.display().to_string(),
            root,
        };
        fixture.write_package(strategies);
        fixture.run(&["init", "--game", &fixture.game]);
        fixture.write_mods(winners, strategies.has_loader);
        return fixture;
    }

    /// Write the package anew, as an update of it would.
    pub fn write_package(&self, strategies: Strategies<'_>)
    {
        let package = &self.package;
        fs::create_dir_all(package.join("plugins")).expect("create package folder");
        let infrastructure = if strategies.has_loader { ", \"infrastructure\"" } else { "" };
        let deployment = if strategies.deployment.is_some() { ", \"deployment\"" } else { "" };
        write(
            package,
            "package.toml",
            &format!(
                "id = \"strategy-seventh\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"strategy-seventh\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"plugins\", \"strategies\", \"load-order\", \"conflicts\"{infrastructure}{deployment}]\ndepends = []\n"
            ),
        );
        write(package, "discovery.toml", "[discovery]\nexecutables = [\"StrategySeventh.exe\"]\n");
        write(
            package,
            "variants.toml",
            "[[variant]]\nid = \"strategy-classic\"\ndisplay_name = \"Strategy Classic\"\nexecutables = [\"StrategySeventh.exe\"]\n",
        );
        write(
            package,
            "game.toml",
            "[game]\nname = \"Strategy Seventh\"\n",
        );
        if strategies.has_loader
        {
            write(
                package,
                "infrastructure.toml",
                "[[runtime]]\nname = \"ModLoader\"\nasi = \"modloader.asi\"\nfolder = \"modloader\"\nkind = \"modloader\"\ncapabilities = [\"folder-priorities\"]\nconfig_file = \"modloader.ini\"\n\n[runtime.profiles]\ndefault = \"Default\"\nmanaged_prefix = \"SAMM_\"\nsection_prefix = \"Profiles.{profile}.\"\nrule_sections = [\"Priority\", \"IgnoreMods\", \"IgnoreFiles\"]\n",
            );
        }
        write(package, "placement.toml", "[destinations]\n\"direct-managed\" = \"mods/{package}\"\n");
        write(
            package,
            "plugins.toml",
            "[[plugin]]\nid = \"seventh.order\"\nmodule = \"plugins/order.wasm\"\ncontract = \"1.0\"\noperations = [\"resolve_load_order\"]\n\n[[plugin]]\nid = \"seventh.conflicts\"\nmodule = \"plugins/conflicts.wasm\"\ncontract = \"1.0\"\noperations = [\"resolve_conflicts\"]\n",
        );
        write(
            package,
            "strategies.toml",
            "[[strategy]]\nid = \"seventh-order\"\nconcern = \"load-order\"\nplugin = \"seventh.order\"\n\n[[strategy]]\nid = \"seventh-conflicts\"\nconcern = \"conflicts\"\nplugin = \"seventh.conflicts\"\n",
        );
        let order = if strategies.order.is_some() { "seventh-order" } else { "none" };
        write(package, "load-order.toml", &format!("[load_order]\nstrategy = \"{order}\"\n"));
        let conflicts = if strategies.conflicts.is_some() { "seventh-conflicts" } else { "path" };
        write(package, "conflicts.toml", &format!("[conflicts]\nstrategy = \"{conflicts}\"\n"));
        if let Some(answer) = strategies.deployment
        {
            write(package, "deployment.toml", "[deployment]\nstrategy = \"seventh-deployment\"\n");
            append(package, "plugins.toml", &plugin_table("deployment", "resolve_deployment"));
            append(
                package,
                "strategies.toml",
                "\n[[strategy]]\nid = \"seventh-deployment\"\nconcern = \"deployment\"\nplugin = \"seventh.deployment\"\n",
            );
            write_answering_module(&package.join("plugins/deployment.wasm"), answer);
        }
        if let Some(answer) = strategies.verdict
        {
            append(package, "plugins.toml", &plugin_table("verdict", "validate_deployment_plan"));
            write_answering_module(&package.join("plugins/verdict.wasm"), answer);
        }
        write_answering_module(&package.join("plugins/order.wasm"), strategies.order.unwrap_or("{}"));
        write_answering_module(&package.join("plugins/conflicts.wasm"), strategies.conflicts.unwrap_or("{}"));
    }

    fn write_mods(&self, winners: &Value, has_loader: bool)
    {
        let mut entries = Vec::new();
        for (id, load_order) in LOAD_ORDER
        {
            let source = self.root.with_file_name("sources").join(id);
            fs::create_dir_all(source.join("payload")).expect("create source");
            fs::write(source.join("payload").join("shared.cfg"), copy_of(id)).expect("write payload");
            let (target, kind) = if has_loader
            {
                (format!("modloader/{id}"), "modloader")
            }
            else
            {
                ("data".to_string(), "direct-managed")
            };
            write_mod_config(&self.root, id, &source, &target, kind);
            let config = self.root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": load_order,
                "config": config.display().to_string(),
            }));
        }
        let profile = serde_json::json!({
            "version": 1,
            "name": PROFILE,
            "game_root": self.game,
            "winners": winners,
            "mods": entries,
        });
        let profiles = self.root.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        fs::write(
            profiles.join(format!("{PROFILE}.json")),
            serde_json::to_string_pretty(&profile).expect("serialize profile"),
        )
        .expect("write profile");
    }

    pub fn run(&self, arguments: &[&str]) -> Output
    {
        return run_with_env(&self.root, arguments, &self.environment());
    }

    /// Run a command on the fixture's profile and parse the JSON it prints.
    pub fn report(&self, command: &[&str]) -> Value
    {
        let mut arguments = command.to_vec();
        arguments.extend([PROFILE, "--game", &self.game, "--json"]);
        let output = self.run(&arguments);
        return serde_json::from_slice(&output.stdout).expect("the command prints one JSON document");
    }

    /// Run a command on the fixture's profile that must be refused, and return
    /// everything it printed.
    pub fn refusal(&self, command: &[&str]) -> String
    {
        let mut arguments = command.to_vec();
        arguments.extend([PROFILE, "--game", &self.game]);
        let output = run_failing_with_env(&self.root, &arguments, &self.environment());
        return format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn environment(&self) -> [(&str, &str); 2]
    {
        return [
            ("SA_MOD_MANAGER_PACKAGE_ROOTS", self.packages.as_str()),
            ("SA_MOD_MANAGER_CONFIG", self.config.as_str()),
        ];
    }

    /// Whose copy of the shared file a journaled run leaves in the game folder,
    /// cleaned up again.
    pub fn deployed_by_run(&self) -> String
    {
        self.run(&["prepare-run", PROFILE, "--game", &self.game]);
        let deployed = provider_line(&self.root.join(SHARED_TARGET));
        self.clean_up_last_run();
        assert!(!self.root.join(SHARED_TARGET).exists(), "cleanup removes what the run placed");
        return deployed;
    }

    /// The ModLoader priorities a journaled run writes, cleaned up again.
    pub fn priorities_of_run(&self) -> BTreeMap<String, i32>
    {
        self.run(&["prepare-run", PROFILE, "--game", &self.game]);
        let priorities = managed_priorities(&self.root);
        self.clean_up_last_run();
        return priorities;
    }

    fn clean_up_last_run(&self)
    {
        let journal = self.journals().pop().expect("the run wrote a journal");
        self.run(&["cleanup-run", &journal.display().to_string(), "--game", &self.game]);
    }

    /// Every run journal, oldest first.
    pub fn journals(&self) -> Vec<PathBuf>
    {
        let mut journals: Vec<PathBuf> = fs::read_dir(self.root.join(".sa-mod-manager").join("journals"))
            .map(|entries| {
                return entries
                    .filter_map(|entry| return entry.ok())
                    .map(|entry| return entry.path())
                    .filter(|path| return path.extension().is_some_and(|extension| return extension == "journal"))
                    .collect();
            })
            .unwrap_or_default();
        journals.sort_by_key(|path| return journal_created(path));
        return journals;
    }

    /// Whose copy of the shared file an environment built from the profile holds.
    pub fn deployed_by_environment(&self) -> String
    {
        return provider_line(&self.build_environment().join(SHARED_TARGET));
    }

    /// The ModLoader priorities an environment built from the profile holds.
    pub fn priorities_of_environment(&self) -> BTreeMap<String, i32>
    {
        return managed_priorities(&self.build_environment());
    }

    fn build_environment(&self) -> PathBuf
    {
        let report = self.report(&["environment", "rebuild", "--copy"]);
        let environment = report
            .pointer("/environment_root")
            .and_then(Value::as_str)
            .expect("the build names its environment");
        return PathBuf::from(environment);
    }

    /// Whose copy of the shared file a VFS launch would show the game: folders
    /// in mount order, then file overlays, the last one winning.
    pub fn deployed_by_vfs(&self) -> String
    {
        let plan = self.report(&["vfs", "plan"]);
        let mut shown = None;
        for mount in plan.pointer("/mounts").and_then(Value::as_array).expect("mounts")
        {
            let source = Path::new(mount.pointer("/source").and_then(Value::as_str).expect("mount source"));
            assert_eq!(mount.pointer("/target"), Some(&Value::from("data")));
            let copy = source.join("shared.cfg");
            if copy.is_file()
            {
                shown = Some(provider_line(&copy));
            }
        }
        for file in plan.pointer("/files").and_then(Value::as_array).expect("files")
        {
            if file.pointer("/target") == Some(&Value::from(SHARED_TARGET))
            {
                let source = file.pointer("/source").and_then(Value::as_str).expect("overlay source");
                shown = Some(provider_line(Path::new(source)));
            }
        }
        return shown.expect("the plan shows the shared file");
    }

    /// The conflict report's row for the shared file.
    pub fn reported_conflict(&self) -> Value
    {
        let report = self.report(&["conflicts"]);
        let conflicts = report
            .as_array()
            .or_else(|| return report.pointer("/conflicts").and_then(Value::as_array))
            .expect("conflict rows");
        return conflicts
            .iter()
            .find(|conflict| return conflict.pointer("/target") == Some(&Value::from(SHARED_TARGET)))
            .cloned()
            .expect("the shared file is reported");
    }

    /// Assert that the run, the environment, the VFS plan and every report give
    /// the shared file to `winner`.
    pub fn assert_winner_everywhere(&self, winner: &str)
    {
        let expected = format!("from {winner}");
        assert_eq!(self.deployed_by_run(), expected, "journaled run");
        assert_eq!(self.deployed_by_environment(), expected, "environment build");
        assert_eq!(self.deployed_by_vfs(), expected, "VFS mount plan");
        assert_eq!(self.reported_conflict().pointer("/winner"), Some(&Value::from(winner)), "conflict report");
        let explained = self.report_for_file("explain");
        assert_eq!(explained.pointer("/matches/0/winner"), Some(&Value::from(winner)), "explain");
        let configs = self.report(&["configs"]);
        assert_eq!(
            configs.pointer("/0/settings").and_then(Value::as_u64),
            Some(settings_of(winner)),
            "the config listing counts the settings of the copy that is deployed: {configs}"
        );
    }

    fn report_for_file(&self, command: &str) -> Value
    {
        let output = self.run(&[command, SHARED_TARGET, "--profile", PROFILE, "--game", &self.game, "--json"]);
        return serde_json::from_slice(&output.stdout).expect("the command prints one JSON document");
    }

    /// Assert that a run, an environment build and a VFS plan are all refused
    /// for `reason`, with nothing written to the game folder.
    pub fn assert_refused_everywhere(&self, reason: &str)
    {
        for command in [&["prepare-run"][..], &["environment", "build", "--copy"][..], &["vfs", "plan"][..]]
        {
            let printed = self.refusal(command);
            assert!(printed.contains(reason), "{command:?}: {printed}");
        }
        assert!(!self.root.join(SHARED_TARGET).exists(), "a refused run places nothing");
        assert!(self.journals().is_empty(), "a refused run writes no journal");
    }

    pub fn remove(self)
    {
        let base = self.root.parent().expect("the fixture folder").to_path_buf();
        fs::remove_dir_all(&base).expect("remove fixture");
    }
}

/// A mod's copy of the shared file: a line naming the mod, then its settings.
fn copy_of(id: &str) -> String
{
    let settings: String = (0..settings_of(id)).map(|index| return format!("setting{index} = 1\n")).collect();
    return format!("from {id}\n{settings}");
}

/// How many settings a mod's copy holds; no two mods have the same number.
fn settings_of(id: &str) -> u64
{
    return if id == "alpha" { 1 } else { 2 };
}

/// The line of a deployed copy that names the mod it came from.
fn provider_line(copy: &Path) -> String
{
    let text = fs::read_to_string(copy).expect("read the deployed copy");
    return text.lines().next().expect("the copy names its mod").to_string();
}

/// The folder priorities in the profile's own section of `root`'s ModLoader ini.
fn managed_priorities(root: &Path) -> BTreeMap<String, i32>
{
    let text = fs::read_to_string(root.join("modloader").join("modloader.ini")).expect("read the ModLoader ini");
    let section = format!("[Profiles.SAMM_{PROFILE}.Priority]");
    return text
        .lines()
        .map(str::trim)
        .skip_while(|line| return !line.eq_ignore_ascii_case(&section))
        .skip(1)
        .take_while(|line| return !line.starts_with('['))
        .filter_map(|line| return line.split_once('='))
        .map(|(folder, priority)| {
            let priority = priority.trim().parse().expect("a priority is a number");
            return (folder.trim().to_string(), priority);
        })
        .collect();
}

/// The declaration of one more plugin of the package, `seventh.<name>`.
fn plugin_table(name: &str, operation: &str) -> String
{
    return format!(
        "\n[[plugin]]\nid = \"seventh.{name}\"\nmodule = \"plugins/{name}.wasm\"\ncontract = \"1.0\"\noperations = [\"{operation}\"]\n"
    );
}

fn append(package: &Path, name: &str, text: &str)
{
    let written = fs::read_to_string(package.join(name)).expect("read the package file");
    write(package, name, &format!("{written}{text}"));
}

fn write(package: &Path, name: &str, text: &str)
{
    fs::write(package.join(name), text).expect("write package file");
}

/// A plugin module that answers every request with `answer`.
fn write_answering_module(path: &Path, answer: &str)
{
    let wat = format!(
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
        answer.replace('"', "\\\""),
        answer.len()
    );
    fs::write(path, wat::parse_str(&wat).expect("compile plugin module")).expect("write plugin module");
}
