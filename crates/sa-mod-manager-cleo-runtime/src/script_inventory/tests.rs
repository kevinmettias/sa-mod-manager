//! Tests for script version labels, the bundled plugin checklist and the file header checks.

use super::{SAMPLE_SRTTR_FILE, bundled_plugin_status, cleo_script_version, is_cleo_module, is_pe_image};
use crate::CleoLayout;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// A folder of its own for one test, removed when the test ends.
struct Folder(PathBuf);

impl Folder
{
    fn new(tag: &str) -> Self
    {
        let path = std::env::temp_dir().join(format!("sa-mod-manager-cleo-runtime-{tag}-{}", std::process::id()));
        fs::create_dir_all(&path).expect("create the folder");
        return Self(path);
    }

    fn holding(&self, name: &str, bytes: &[u8]) -> PathBuf
    {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write the file");
        return path;
    }
}

impl Drop for Folder
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn layout_with_labels() -> CleoLayout
{
    return CleoLayout {
        game_root: PathBuf::from("game"),
        folder: PathBuf::from("game/CLEO"),
        plugins: PathBuf::from("game/CLEO/cleo_plugins"),
        modules: PathBuf::from("game/CLEO/cleo_modules"),
        text: None,
        saves: None,
        config_file: None,
        opcode_database: None,
        log: None,
        asi_names: Vec::new(),
        cleo5_markers: Vec::new(),
        cleo5_plugin_prefix: None,
        cleo5_plugin_extension: None,
        blacklisted_plugins: Vec::new(),
        bundled_plugins: Vec::new(),
        script_extensions: vec!["cs".to_string(), "cs4".to_string()],
        config_highlights: BTreeMap::new(),
        script_version_labels: BTreeMap::from([("cs4".to_string(), "CLEO4 compat".to_string())]),
        script_version_default: Some("CLEO5".to_string()),
    };
}

#[test]
fn a_script_is_called_by_its_ending_and_otherwise_by_the_default()
{
    let layout = layout_with_labels();
    assert_eq!(cleo_script_version(Path::new("a/legacy.CS4"), Some(&layout)), Some("CLEO4 compat"));
    assert_eq!(cleo_script_version(Path::new("a/speedo.cs"), Some(&layout)), Some("CLEO5"));
    assert_eq!(cleo_script_version(Path::new("a/speedo.cs"), None), None);
}

#[test]
fn the_bundled_checklist_marks_installed_and_missing_plugins()
{
    let installed = BTreeSet::from(["sa.inifiles".to_string(), "sa.audio".to_string()]);
    let bundled = ["SA.Audio", "SA.IniFiles", "SA.Text"].map(str::to_string);
    assert_eq!(
        bundled_plugin_status(&installed, &bundled),
        vec![("SA.Audio", true), ("SA.IniFiles", true), ("SA.Text", false)]
    );
}

#[test]
fn a_module_is_known_by_its_header()
{
    let folder = Folder::new("module");
    assert!(is_cleo_module(&folder.holding("lib.s", &SAMPLE_SRTTR_FILE)));
    assert!(!is_cleo_module(&folder.holding("bad.s", b"not a module")));
}

#[test]
fn a_plugin_library_is_told_from_script_bytecode()
{
    let folder = Folder::new("library");
    assert!(is_pe_image(&folder.holding("plugin.cleo", b"MZ\x90\x00rest of a library")));
    assert!(!is_pe_image(&folder.holding("script.cs", b"\x02\x00\x01\x00\x00\x00\x00")));
    assert!(!is_pe_image(&folder.holding("empty.cleo", b"")));
    assert!(!is_pe_image(&folder.0.join("missing.cleo")));
}
