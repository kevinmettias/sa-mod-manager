//! Updating and appending install roots in an existing mod.json.

use super::*;

/// Fixture values: the mod config under judgment is what these name.
pub(super) const SAMPLE_ROOT_COUNT: usize = 2;

#[test]
fn update_mod_config_install_root_preserves_config_and_writes_optional()
{
    let root = test_root("update_mod_config_root");
    let config_path = root.join("mod.json");
    fs::write(
        &config_path,
        r#"{
  "version": 1,
  "id": "test_mod",
  "package": "package.wrap",
  "enabled": true,
  "install_roots": [
    {
      "source": "old",
      "target": "modloader/old",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "notes": ["keep me"]
}
"#,
    )
    .expect("the test fixture is created before this assertion reads it");
    let updated = ModInstallRootJson {
        source: "files/CLEO".to_string(),
        target: "CLEO".to_string(),
        kind: "cleo".to_string(),
        enabled: false,
        optional: true,
    };

    update_mod_config_install_root(&config_path, 0, &updated)
        .expect("the test fixture is created before this assertion reads it");

    let parsed = read_mod_config_json(&config_path)
        .expect("the test fixture is created before this assertion reads it");
    let edited = parsed.install_roots.first().expect("the edited root");
    assert_eq!(edited.source, "files/CLEO");
    assert_eq!(edited.target, "CLEO");
    assert_eq!(edited.kind, "cleo");
    assert!(!edited.enabled);
    assert!(edited.optional);
    let text = fs::read_to_string(&config_path)
        .expect("the test fixture is created before this assertion reads it");
    assert!(text.contains("keep me"));
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn append_install_root_adds_once_and_dedups()
{
    let root = test_root("append_mod_config_root");
    let config_path = root.join("mod.json");
    fs::write(
        &config_path,
        r#"{
  "version": 1,
  "id": "test_mod",
  "package": "package.wrap",
  "enabled": true,
  "install_roots": [
    {
      "source": "old",
      "target": "modloader/old",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "notes": ["keep me"]
}
"#,
    )
    .expect("the test fixture is created before this assertion reads it");
    let added = ModInstallRootJson {
        source: "files/CLEO".to_string(),
        target: "CLEO".to_string(),
        kind: "cleo".to_string(),
        enabled: true,
        optional: false,
    };

    // First append writes and reports it added.
    assert!(
        append_mod_config_install_root(&config_path, &added)
            .expect("the test fixture is created before this assertion reads it")
    );
    let parsed = read_mod_config_json(&config_path)
        .expect("the test fixture is created before this assertion reads it");
    assert_eq!(parsed.install_roots.len(), SAMPLE_ROOT_COUNT);
    assert_eq!(parsed.install_roots.get(1).expect("the appended root").source, "files/CLEO");
    // Other fields and the original root survive.
    assert_eq!(parsed.install_roots.first().expect("the original root").source, "old");
    assert!(
        fs::read_to_string(&config_path)
            .expect("the test fixture is created before this assertion reads it")
            .contains("keep me")
    );

    // Re-appending the same source/target/kind is a no-op.
    assert!(
        !append_mod_config_install_root(&config_path, &added)
            .expect("the test fixture is created before this assertion reads it")
    );
    let reparsed = read_mod_config_json(&config_path)
        .expect("the test fixture is created before this assertion reads it");
    assert_eq!(reparsed.install_roots.len(), SAMPLE_ROOT_COUNT);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
