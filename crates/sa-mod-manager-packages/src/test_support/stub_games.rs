//! Packages for invented games, loaded beside the shipped ones for one test.
//!
//! A test that needs a lookup to see two games, or a game whose save strategy
//! is a plugin, writes such packages to its fixture folder and loads them for
//! its own thread. Production entry points then resolve them like any package.

use crate::package_store::{
    MODULE_CONTRACT, PACKAGE_CONTRACT, PackageSet, load_packages, platform_package_roots,
};
use crate::prelude::*;
use std::cell::RefCell;

/// The package root a test added, with everything loaded once it was.
struct Added
{
    root: PathBuf,
    packages: Option<PackageSet>,
}

thread_local! {
    static ADDED: RefCell<Option<Added>> = const { RefCell::new(None) };
}

/// Loads the packages under a folder beside the shipped ones, for lookups made
/// on this thread, until it is dropped.
pub struct AddedPackages;

impl AddedPackages
{
    pub fn load(root: &Path) -> Self
    {
        ADDED.set(Some(Added { root: root.to_path_buf(), packages: None }));
        let roots = platform_package_roots().fixture("package roots");
        let packages = load_packages(&roots).fixture("load the added packages");
        ADDED.with_borrow_mut(|added| {
            if let Some(added) = added
            {
                added.packages = Some(packages);
            }
        });
        return Self;
    }
}

impl Drop for AddedPackages
{
    fn drop(&mut self)
    {
        ADDED.set(None);
    }
}

/// The package root a test added on this thread.
pub fn added_package_root() -> Option<PathBuf>
{
    return ADDED.with_borrow(|added| return added.as_ref().map(|added| return added.root.clone()));
}

/// Every loaded package, when a test added some on this thread.
pub fn packages_with_added() -> Option<PackageSet>
{
    return ADDED.with_borrow(|added| return added.as_ref()?.packages.clone());
}

/// A package for an invented game with one plugin.
pub struct StubGame<'a>
{
    pub id: &'a str,
    /// The operations its plugin declares.
    pub operations: &'a [&'a str],
    /// The plugin gives `accepted` to a request that contains `needle`, and
    /// `refused` to any other. An empty needle is in every request.
    pub needle: &'a str,
    pub accepted: &'a str,
    pub refused: &'a str,
    /// Further capabilities, by name (`saves`) with the text of their file.
    pub capabilities: &'a [(&'a str, &'a str)],
}

impl StubGame<'_>
{
    /// The executable that marks an install of this game.
    pub fn executable(&self) -> String
    {
        return format!("{}.exe", self.id);
    }

    /// The id of this game's plugin.
    pub fn plugin_id(&self) -> String
    {
        return format!("{}.stub", self.id);
    }

    /// Write the package under `packages`.
    pub fn write(&self, packages: &Path)
    {
        self.write_depending_on(packages, &[]);
    }

    /// Write the package under `packages`, building on the packages `depends`.
    pub fn write_depending_on(&self, packages: &Path, depends: &[&str])
    {
        self.write_files(packages);
        let discovery = format!("[discovery]\nexecutables = [\"{}\"]\n", self.executable());
        fs::write(packages.join(self.id).join("discovery.toml"), discovery)
            .fixture("write the stub discovery rules");
        self.write_manifest(packages, depends, &["discovery", "plugins"]);
    }

    /// Write the package under `packages` as one that belongs to no game.
    pub fn write_shared(&self, packages: &Path)
    {
        self.write_files(packages);
        self.write_manifest(packages, &[], &["plugins"]);
    }

    fn write_manifest(&self, packages: &Path, depends: &[&str], own: &[&str])
    {
        let list = |names: &[&str]| {
            let quoted: Vec<String> =
                names.iter().map(|name| return format!("\"{name}\"")).collect();
            return quoted.join(", ");
        };
        let capabilities: Vec<&str> = own
            .iter()
            .copied()
            .chain(self.capabilities.iter().map(|(name, _)| return *name))
            .collect();
        let manifest = format!(
            "id = \"{id}\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = [{}]\ndepends = [{}]\n",
            list(&capabilities),
            list(depends),
            id = self.id
        );
        fs::write(packages.join(self.id).join("package.toml"), manifest)
            .fixture("write the stub manifest");
    }

    /// Say which files the plugin reads as archives. A package whose plugin
    /// has the `archive_format` operation is only valid with it.
    pub fn declare_archives(&self, packages: &Path, extension: &str)
    {
        let declared = packages.join(self.id).join("plugins.toml");
        let text = fs::read_to_string(&declared).fixture("read the plugin declaration");
        fs::write(&declared, format!("{text}archive_extensions = [\"{extension}\"]\n"))
            .fixture("declare the archive extension");
    }

    /// Write everything but the manifest and the rules that find an install.
    fn write_files(&self, packages: &Path)
    {
        let directory = packages.join(self.id);
        fs::create_dir_all(&directory).fixture("create the stub package");
        let operations: Vec<String> =
            self.operations.iter().map(|operation| return format!("\"{operation}\"")).collect();
        let plugins = format!(
            "[[plugin]]\nid = \"{}\"\nmodule = \"plugin.wasm\"\ncontract = \"{MODULE_CONTRACT}\"\noperations = [{}]\n",
            self.plugin_id(),
            operations.join(", ")
        );
        fs::write(directory.join("plugins.toml"), plugins).fixture("write the stub plugins");
        for (name, text) in self.capabilities
        {
            // The capabilities whose file is not named after them.
            let file = match *name
            {
                "content-categories" => "categories.toml".to_string(),
                "compatibility-rules" => "compatibility-rules.json".to_string(),
                other => format!("{other}.toml"),
            };
            fs::write(directory.join(file), text)
                .fixture("write the stub capability");
        }
        let module = matching_module(self.needle, self.accepted, self.refused);
        fs::write(directory.join("plugin.wasm"), module).fixture("write the stub plugin");
    }

    /// Write an install of this game at `root`.
    pub fn install(&self, root: &Path)
    {
        fs::create_dir_all(root).fixture("create the stub install");
        fs::write(root.join(self.executable()), b"stub").fixture("write the stub executable");
    }
}

/// Where the module keeps its needle and answers, below the request buffer.
const NEEDLE_AT: usize = 0;
const ACCEPTED_AT: usize = 1024;
const REFUSED_AT: usize = 16 * 1024;
const REQUEST_AT: usize = 32 * 1024;

/// A module whose `run` searches the request for `needle` and answers with
/// `accepted` or `refused`.
fn matching_module(needle: &str, accepted: &str, refused: &str) -> Vec<u8>
{
    let text = |value: &str| {
        return value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    };
    let answer = |at: usize, value: &str| return (at << 32) | value.len();
    let wat = format!(
        r#"(module
            (memory (export "memory") 16)
            (global $next (mut i32) (i32.const {REQUEST_AT}))
            (data (i32.const {NEEDLE_AT}) "{needle}")
            (data (i32.const {ACCEPTED_AT}) "{accepted_text}")
            (data (i32.const {REFUSED_AT}) "{refused_text}")
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (func (export "run") (param $ptr i32) (param $len i32) (result i64)
                (local $start i32)
                (local $matched i32)
                (block $absent
                    (loop $from_start
                        (br_if $absent (i32.gt_s
                            (i32.add (local.get $start) (i32.const {needle_length}))
                            (local.get $len)))
                        (local.set $matched (i32.const 0))
                        (block $differs
                            (loop $next_byte
                                (if (i32.eq (local.get $matched) (i32.const {needle_length}))
                                    (then (return (i64.const {found}))))
                                (br_if $differs (i32.ne
                                    (i32.load8_u (i32.add
                                        (local.get $ptr)
                                        (i32.add (local.get $start) (local.get $matched))))
                                    (i32.load8_u (i32.add
                                        (i32.const {NEEDLE_AT})
                                        (local.get $matched)))))
                                (local.set $matched
                                    (i32.add (local.get $matched) (i32.const 1)))
                                (br $next_byte)))
                        (local.set $start (i32.add (local.get $start) (i32.const 1)))
                        (br $from_start)))
                (i64.const {absent})))"#,
        needle = text(needle),
        needle_length = needle.len(),
        accepted_text = text(accepted),
        refused_text = text(refused),
        found = answer(ACCEPTED_AT, accepted),
        absent = answer(REFUSED_AT, refused),
    );
    return wat::parse_str(&wat).expect("compile the stub plugin");
}
