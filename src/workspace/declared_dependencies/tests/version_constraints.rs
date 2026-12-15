//! Tests that a requirement's version predicate is checked against the chosen provider's declared version.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_version_predicate_decides_whether_the_provider_satisfies()
{
    let root = fixture_root();
    let fixture = DeclaredFixture {
        metadata_id: "app",
        format: "fabric",
        depends: &[],
        versioned_depends: &[
            ("librarymod", ">=1.0"),
            ("librarymod", ">=2.0"),
            ("librarymod", "git"),
        ],
        breaks: &[],
    };
    write_mod_fixture(&root, "app", &fixture);
    write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "library", ProfileRowState::Enabled);
    let requirements = collect_declared_requirements(&root, "test").fixture("collect");
    let status_for = |predicate: &str| -> &str {
        &requirements
            .iter()
            .find(|requirement| requirement.version.as_deref() == Some(predicate))
            .fixture("versioned requirement")
            .status
    };
    assert_eq!(status_for(">=1.0"), DECLARED_STATUS_SATISFIED);
    assert_eq!(
        status_for(">=2.0"),
        DECLARED_STATUS_VERSION_MISMATCH,
        "the provider's 1.0.0 does not satisfy >=2.0"
    );
    assert_eq!(
        status_for("git"),
        DECLARED_STATUS_SATISFIED,
        "a predicate that cannot be compared is not a mismatch"
    );
    let mismatch = requirements
        .iter()
        .find(|requirement| requirement.version.as_deref() == Some(">=2.0"))
        .fixture("mismatch row");
    assert_eq!(mismatch.provider_version.as_deref(), Some("1.0.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_version_requirement_reads_the_chosen_providers_version()
{
    // The version check took the first library row declaring the
    // dependency id (sorted by mod id), not the provider chosen for it:
    // a disabled old copy's 1.0.0 was compared although the enabled
    // provider supplies 2.0.0 (and the reverse hid a real mismatch).
    let root = fixture_root();
    let fixture = DeclaredFixture {
        metadata_id: "app",
        format: "fabric",
        depends: &[],
        versioned_depends: &[("librarymod", ">=2.0")],
        breaks: &[],
    };
    write_mod_fixture(&root, "app", &fixture);
    write_mod(&root, "alpha", "librarymod", ModLinks { depends: &[], breaks: &[] });
    write_mod(&root, "zeta", "librarymod", ModLinks { depends: &[], breaks: &[] });
    let zeta = state_directory(&root).join("mods").join("zeta").join("mod.json");
    let mut config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&zeta).fixture("read")).fixture("parse");
    config
        .pointer_mut("/package_metadata/0")
        .and_then(serde_json::Value::as_object_mut)
        .fixture("the first package metadata entry")
        .insert("version".to_string(), serde_json::json!("2.0.0"));
    write_json(&zeta, &config);
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "alpha", ProfileRowState::Disabled);
    write_profile_row(&root, "zeta", ProfileRowState::Enabled);

    let requirements = collect_declared_requirements(&root, "test").fixture("collect");
    let row = requirements
        .iter()
        .find(|requirement| requirement.dependency == "librarymod")
        .fixture("requirement row");
    assert_eq!(row.provider.as_deref(), Some("zeta"));
    assert_eq!(row.provider_version.as_deref(), Some("2.0.0"), "the chosen provider's version"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(row.status, DECLARED_STATUS_SATISFIED);
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_disabled_provider_with_the_wrong_version_is_not_enabled()
{
    let root = fixture_root();
    let fixture = DeclaredFixture {
        metadata_id: "app",
        format: "fabric",
        depends: &[],
        versioned_depends: &[("librarymod", ">=2.0")],
        breaks: &[],
    };
    write_mod_fixture(&root, "app", &fixture);
    write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "library", ProfileRowState::Disabled);
    let requirements = collect_declared_requirements(&root, "test").fixture("collect");
    let mismatched = requirements
        .iter()
        .find(|requirement| requirement.dependency == "librarymod")
        .fixture("requirement");
    assert_eq!(mismatched.status, DECLARED_STATUS_VERSION_MISMATCH);
    assert!(!mismatched.provider_enabled);

    let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
    assert!(report.enabled.is_empty(), "enabling would not satisfy it");
    assert_eq!(report.refused.len(), 1);
    assert_eq!(report.refused.first().fixture("one refused dependency").dependency, "librarymod");
    let profile = load_profile_for_edit(&root, "test").fixture("read profile");
    assert!(profile
        .mods
        .iter()
        .any(|entry| entry.id == "library" && !entry.enabled));
    crate::test_support::remove_fixture_tree(&root);
}
