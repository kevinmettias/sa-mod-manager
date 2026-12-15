//! Tests that `deps --satisfy` enables an imported provider once and never into a declared conflict.

use crate::prelude::FixtureValue;
use super::*;

/// Each side of the declared conflict, by mod id.
pub(super) const SAMPLE_BREAK_CASES: [(&[&str], &[&str]); 2] =
    [(&["librarymod"], &[]), (&[], &["rivalmod"])];

#[test]
fn satisfy_never_enables_a_provider_into_a_declared_conflict()
{
    // Preflight's warning says "run `deps --satisfy`", and satisfy enabled
    // the provider even though an enabled mod declares a conflict with it
    // (or it with an enabled mod): the warning became a blocker.
    for (rival_breaks, library_breaks) in SAMPLE_BREAK_CASES
    {
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
        write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: library_breaks });
        write_mod(&root, "rival", "rivalmod", ModLinks { depends: &[], breaks: rival_breaks });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "library", ProfileRowState::Disabled);
        write_profile_row(&root, "rival", ProfileRowState::Enabled);

        let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");

        assert!(report.enabled.is_empty(), "{:?}", report.enabled);
        assert_eq!(report.conflicting.len(), 1, "{:?}", report.conflicting);
        let profile = load_profile_for_edit(&root, "test").fixture("read profile");
        assert!(
            profile
                .mods
                .iter()
                .any(|entry| entry.id == "library" && !entry.enabled),
            "the provider stays off"
        );
        assert!(
            collect_declared_requirements(&root, "test")
                .fixture("recollect")
                .iter()
                .all(|requirement| requirement.status != DECLARED_STATUS_CONFLICTING)
        );
        crate::test_support::remove_fixture_tree(&root);
    }
}

#[test]
fn satisfy_enables_the_imported_provider_once()
{
    let root = fixture_root();
    write_mod(&root, "app", "app", ModLinks { depends: &["librarymod"], breaks: &[] });
    write_mod(&root, "library", "librarymod", ModLinks { depends: &[], breaks: &[] });
    write_profile_row(&root, "app", ProfileRowState::Enabled);
    write_profile_row(&root, "library", ProfileRowState::Disabled);
    let report = satisfy_declared_dependencies(&root, "test").fixture("satisfy");
    assert_eq!(report.enabled.len(), 1);
    let enabled = report.enabled.first().fixture("one enabled provider");
    assert_eq!(enabled.provider, "library");
    assert_eq!(enabled.dependent, "app");
    assert!(report.missing.is_empty());
    let requirements = collect_declared_requirements(&root, "test").fixture("recollect");
    assert_eq!(
        status_of(&requirements, "librarymod"),
        DECLARED_STATUS_SATISFIED
    );
    // A second pass has nothing left to enable.
    let again = satisfy_declared_dependencies(&root, "test").fixture("satisfy again");
    assert!(again.enabled.is_empty());
    let profile = load_profile_for_edit(&root, "test").fixture("read profile");
    assert_eq!(
        profile
            .mods
            .iter()
            .filter(|entry| entry.id == "library")
            .count(),
        1
    );
    assert!(profile
        .mods
        .iter()
        .any(|entry| entry.id == "library" && entry.enabled));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
