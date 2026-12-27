//! Tests that each declared requirement or conflict is classified with the right status, including Forge orderings and mods the run skips.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn declared_requirements_are_classified()
{
    let root = fixture_root();
    // The app names its dependency by ecosystem id, not by library id.
    write_mod(&root, "app", "app", ModLinks { depends: &["librarymod", "fabricloader", "absentmod"], breaks: &["rivalmod"] });
    write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
    write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "library", ProfileRowState::Disabled);
    write_profile_row(&root, "rival", ProfileRowState::Enabled);
    let requirements = collect_declared_requirements(&root, "test").fixture("collect");
    assert_eq!(
        status_of(&requirements, "librarymod"),
        DECLARED_STATUS_AVAILABLE
    );
    let library = requirements
        .iter()
        .find(|requirement| requirement.dependency == "librarymod")
        .fixture("library requirement");
    assert_eq!(library.provider.as_deref(), Some("library"));
    assert!(!library.provider_enabled);
    assert_eq!(
        status_of(&requirements, "fabricloader"),
        DECLARED_STATUS_PLATFORM
    );
    assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
    assert_eq!(
        status_of(&requirements, "rivalmod"),
        DECLARED_STATUS_CONFLICTING
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mandatory_forge_dependency_with_an_ordering_is_still_required()
{
    // Forge folds `ordering = AFTER|BEFORE` into the dependency's kind, so
    // a mandatory dependency that also orders itself was read as ordering
    // only: a missing one was never reported and `deps --satisfy` never
    // enabled the mod providing it.
    let root = fixture_root();
    let config = |id: &str, format: &str, dependencies: serde_json::Value| {
        write_json(
            &state_directory(&root).join("mods").join(id).join("mod.json"),
            &serde_json::json!({
                "version": 1,
                "id": id,
                "package": root.join("packages").join(id).display().to_string(),
                "enabled": true,
                "install_roots": [],
                "package_metadata": [{
                    "source": "metadata",
                    "format": format,
                    "id": id,
                    "name": id,
                    "version": "1.0.0",
                    "dependencies": dependencies
                }]
            }),
        );
    };
    config(
        "app",
        "forge",
        serde_json::json!([declared_entry("after", "absentmod"), declared_entry("before", "library")]),
    );
    config("library", "forge", serde_json::json!([]));
    // A plugin's masters order it too, but the game's own masters are no
    // mod the manager could provide: they stay ordering only.
    config("plugin", "bethesda", serde_json::json!([declared_entry("after", "Skyrim.esm")]));
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "library", ProfileRowState::Disabled);
    write_profile_row(&root, "plugin", ProfileRowState::Enabled);

    let requirements = collect_declared_requirements(&root, "test").fixture("collect");

    assert_eq!(status_of(&requirements, "absentmod"), DECLARED_STATUS_MISSING);
    assert_eq!(status_of(&requirements, "library"), DECLARED_STATUS_AVAILABLE);
    assert!(
        !requirements
            .iter()
            .any(|requirement| requirement.dependency == "Skyrim.esm"),
        "{requirements:?}"
    );
    let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
    assert_eq!(report.enabled.len(), 1);
    assert_eq!(report.enabled.first().fixture("one enabled provider").provider, "library");
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn a_mod_the_run_skips_declares_nothing_the_run_needs()
{
    // A mod disabled in its own mod.json is skipped by every run, and
    // preflight reasons about what the run deploys. Its declared
    // dependencies were still checked, so a mod that never deploys
    // blocked the run with a missing or conflicting dependency.
    let root = fixture_root();
    write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &["rivalmod"] });
    write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: &[] });
    let config = state_directory(&root).join("mods").join("app").join("mod.json");
    let mut app: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).fixture("read app")).fixture("parse app");
    app.as_object_mut()
        .fixture("app config object")
        .insert("enabled".to_string(), serde_json::json!(false));
    fs::write(&config, app.to_string()).fixture("turn app off in its mod.json");
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "rival", ProfileRowState::Enabled);

    let requirements = collect_declared_requirements(&root, "test").fixture("collect");

    assert!(
        requirements.iter().all(|requirement| requirement.dependent != "app"),
        "{requirements:?}"
    );
    crate::test_support::remove_fixture_tree(&root);
}
