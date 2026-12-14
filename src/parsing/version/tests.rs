//! Tests for predicate satisfaction, release ordering under each version scheme, and scheme inference.

use std::cmp::Ordering;

use super::*;

#[test]
fn numeric_components_compare_as_numbers()
{
    assert_eq!(version_satisfies("1.2", "1.2.0"), Some(true));
    assert_eq!(version_satisfies("1.2", "1.2.1"), Some(false));
    assert_eq!(version_satisfies(">=1.9", "1.10"), Some(true));
    assert_eq!(version_satisfies("<1.10", "1.9"), Some(true));
    assert_eq!(version_satisfies("v1.2", "1.2.0"), Some(true));
}

#[test]
fn fabric_conjunctions_and_alternatives()
{
    assert_eq!(version_satisfies(">=1.2 <1.4", "1.3.5"), Some(true));
    assert_eq!(version_satisfies(">=1.2 <1.4", "1.4"), Some(false));
    assert_eq!(version_satisfies(">= 1.2 < 1.4", "1.2.9"), Some(true));
    assert_eq!(version_satisfies(">=2 || <1.0", "0.9.1"), Some(true));
    assert_eq!(version_satisfies(">=2 || <1.0", "1.0.0"), Some(false));
    assert_eq!(version_satisfies("*", "4.5.6"), Some(true));
}

#[test]
fn tilde_caret_and_wildcards_bracket_their_range()
{
    assert_eq!(version_satisfies("~1.2", "1.2.9"), Some(true));
    assert_eq!(version_satisfies("~1.2", "1.3.0"), Some(false));
    assert_eq!(version_satisfies("~1", "1.9"), Some(true));
    assert_eq!(version_satisfies("^1.2.3", "1.9.0"), Some(true));
    assert_eq!(version_satisfies("^1.2.3", "2.0.0"), Some(false));
    assert_eq!(version_satisfies("^0.2.3", "0.2.9"), Some(true));
    assert_eq!(version_satisfies("^0.2.3", "0.3.0"), Some(false));
    assert_eq!(version_satisfies("^0.0.3", "0.0.3"), Some(true));
    assert_eq!(version_satisfies("1.2.x", "1.2.7"), Some(true));
    assert_eq!(version_satisfies("1.2.x", "1.3.0"), Some(false));
    assert_eq!(version_satisfies("1.x", "1.99"), Some(true));
}

#[test]
fn maven_ranges_are_inclusive_or_exclusive_at_each_end()
{
    assert_eq!(version_satisfies("[1.20,1.21)", "1.20.5"), Some(true)); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(version_satisfies("[1.20,1.21)", "1.21"), Some(false)); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(version_satisfies("[1.20,1.21)", "1.19.9"), Some(false)); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(version_satisfies("(1.20,1.21]", "1.20"), Some(false));
    assert_eq!(version_satisfies("(1.20,1.21]", "1.21"), Some(true));
    assert_eq!(version_satisfies("[1.20,]", "9.9"), Some(true));
    assert_eq!(version_satisfies("[,1.21)", "1.0"), Some(true)); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(version_satisfies("[1.20]", "1.20.0"), Some(true));
    assert_eq!(version_satisfies("[1.20]", "1.20.1"), Some(false));
}

#[test]
fn shapes_it_cannot_read_are_unknown_not_satisfied()
{
    assert_eq!(version_satisfies("git", "1.0"), None);
    assert_eq!(version_satisfies(">=1.0", "1.2-beta"), None);
    assert_eq!(version_satisfies(">=1.0-beta", "1.2"), None);
    assert_eq!(version_satisfies("", "1.0"), Some(true));
    assert_eq!(version_satisfies("[1.20,1.21)", "unreleased"), None);
}

#[test]
fn release_versions_compare_by_scheme()
{
    assert_eq!(compare_versions_text("1.10", "1.9"), Some(Ordering::Greater));
    assert_eq!(
        compare_release_versions(VersionScheme::Numeric, "v1.2.0", "[1.2]"),
        Some(Ordering::Equal)
    );
    assert_eq!(
        compare_release_versions(VersionScheme::Semver, "1.2.3-beta", "1.2.3"),
        Some(Ordering::Less)
    );
    assert_eq!(
        compare_release_versions(VersionScheme::Semver, "1.2.3-alpha", "1.2.3-beta"),
        Some(Ordering::Less)
    );
    assert_eq!(
        compare_release_versions(VersionScheme::Semver, "1.2.4", "1.2.3"),
        Some(Ordering::Greater)
    );
    assert_eq!(
        compare_release_versions(VersionScheme::BuildId, "build 1234", "1235"),
        Some(Ordering::Less)
    );
    assert_eq!(
        compare_release_versions(VersionScheme::Unknown, "June", "July"),
        None
    );
    assert_eq!(
        compare_release_versions(VersionScheme::Unknown, "June", "june"),
        Some(Ordering::Equal)
    );
}

#[test]
fn release_relations_never_guess()
{
    assert_eq!(
        version_relation(VersionScheme::Numeric, "1.2", "1.3"),
        VersionRelation::Newer
    );
    assert_eq!(
        version_relation(VersionScheme::Numeric, "1.3", "1.2"),
        VersionRelation::Older
    );
    assert_eq!(
        version_relation(VersionScheme::Numeric, "1.2", "1.2.0"),
        VersionRelation::Same
    );
    assert_eq!(
        version_relation(VersionScheme::Unknown, "June", "July"),
        VersionRelation::Unknown
    );
}


#[test]
fn a_prerelease_number_orders_releases_of_one_stage()
{
    // Only the pre-release word was ranked, so every beta was equal:
    // beta.1 -> beta.2 and rc1 -> rc2 read as the same release and the
    // update was never reported.
    for (current, latest) in a_prerelease_number_orders_releases_of_one_stage_cases()
    {
        let scheme = infer_version_scheme(current, latest);
        assert_eq!(
            version_relation(scheme, current, latest),
            VersionRelation::Newer,
            "{current} -> {latest} under {scheme:?}"
        );
    }
    assert_eq!(
        version_relation(VersionScheme::Semver, "2.0.0-beta.2", "2.0.0-beta.2"),
        VersionRelation::Same
    );
}


/// Cases for `a_prerelease_number_orders_releases_of_one_stage`, declared apart from the logic that reads them.
fn a_prerelease_number_orders_releases_of_one_stage_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![ ("2.0.0-beta.1", "2.0.0-beta.2"), ("1.0-rc1", "1.0-rc2"), ("1.2.3-1", "1.2.3-2"), ("2.0.0-beta", "2.0.0-beta.1"), ("2.0.0-rc.3", "2.0.0"), ("2.0.0-preview", "2.0.0"),];
}

#[test]
fn semver_build_metadata_never_affects_the_order()
{
    // Semver orders a release by its version and pre-release only; the
    // `+build` part is ignored. A pre-release carrying build metadata, or
    // build metadata holding a hyphen, read as unknown, so a beta.1 ->
    // beta.2 update built by CI (`+exp.sha.5114f85`) was never reported.
    for (current, latest, expected) in semver_build_metadata_never_affects_the_order_cases()
    {
        assert_eq!(
            version_relation(VersionScheme::Semver, current, latest),
            expected,
            "{current} -> {latest}"
        );
    }
    let scheme = infer_version_scheme("2.0.0-rc.1+build.5", "2.0.0");
    assert_eq!(version_relation(scheme, "2.0.0-rc.1+build.5", "2.0.0"), VersionRelation::Newer);
}



/// Cases for `semver_build_metadata_never_affects_the_order`, declared apart from the logic that reads them.
fn semver_build_metadata_never_affects_the_order_cases() -> Vec<(&'static str, &'static str, VersionRelation)>
{
    return vec![ ("1.2.0-beta.1+exp.sha.5114f85", "1.2.0-beta.2", VersionRelation::Newer), ("1.2.0-rc.1+build.5", "1.2.0+build.9", VersionRelation::Newer), ("1.0.0+build-1", "1.0.0", VersionRelation::Same), ("1.0.0-alpha+001", "1.0.0-alpha+002", VersionRelation::Same),];
}
#[test]
fn versions_with_several_numbers_are_never_glued_into_one_build_id()
{
    // With no declared scheme, any pair that was not plain dotted
    // numbers fell back to build ids, which join every digit into one
    // number: `1.2.1b` (121) read newer than `1.3` (13), `1.0a` and
    // `1.0b` read the same, and build metadata read as an update. A pair
    // the comparator cannot order must stay unknown, never a guess.
    for (current, latest) in versions_with_several_numbers_are_never_glued_into_one_build_id_cases()
    {
        let scheme = infer_version_scheme(current, latest);
        assert_eq!(
            version_relation(scheme, current, latest),
            VersionRelation::Unknown,
            "{current} -> {latest} under {scheme:?}"
        );
    }
    // A real build number still orders.
    let scheme = infer_version_scheme("Build 120", "Build 121");
    assert_eq!(version_relation(scheme, "Build 120", "Build 121"), VersionRelation::Newer);
}



/// Cases for `versions_with_several_numbers_are_never_glued_into_one_build_id`, declared apart from the logic that reads them.
fn versions_with_several_numbers_are_never_glued_into_one_build_id_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![ ("1.2.1b", "1.3"), ("1.0a", "1.0b"), ("MyMod_v2.0.1", "MyMod_v2.1"), ("release-1.9.5", "release-2.0"), ("1.2.3", "1.2.3+20240101"),];
}
#[test]
fn a_date_written_day_or_month_first_is_never_ordered_as_a_number()
{
    // Mod pages often version a release by its date, day or month first:
    // `30.09.2023`, `05.10.2023`, `12.2023`. Read as plain numbers they
    // compared day (or month) first, so the September release read newer
    // than October's and December 2023 newer than January 2024: an older
    // download was offered as the update, and a real one was missed. A
    // date whose order the comparator cannot settle is never guessed.
    for (current, latest) in a_date_written_day_or_month_first_is_never_ordered_as_a_number_cases()
    {
        let scheme = infer_version_scheme(current, latest);
        assert_eq!(
            version_relation(scheme, current, latest),
            VersionRelation::Unknown,
            "{current} -> {latest} under {scheme:?}"
        );
    }
    // Declared a calendar version, it is still never guessed.
    assert_eq!(
        version_relation(VersionScheme::Calver, "05.10.2023", "30.09.2023"),
        VersionRelation::Unknown
    );
    // Year-first dates and ordinary versions still order.
    assert_eq!(
        version_relation(infer_version_scheme("2023.09.30", "2023.10.05"), "2023.09.30", "2023.10.05"),
        VersionRelation::Newer
    );
    assert_eq!(
        version_relation(infer_version_scheme("1.2.3", "1.10"), "1.2.3", "1.10"),
        VersionRelation::Newer
    );
    assert_eq!(
        version_relation(infer_version_scheme("1.2.3045", "1.2.3046"), "1.2.3045", "1.2.3046"),
        VersionRelation::Newer,
        "a build number past any calendar year is no date"
    );
}


/// Cases for `a_date_written_day_or_month_first_is_never_ordered_as_a_number`, declared apart from the logic that reads them.
fn a_date_written_day_or_month_first_is_never_ordered_as_a_number_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![ ("05.10.2023", "30.09.2023"), ("12.03.2021", "01.04.2021"), ("03.12.2023", "01.02.2024"), ("12.2023", "01.2024"),];
}
#[test]
fn schemes_are_inferred_and_parsed()
{
    assert_eq!(
        infer_version_scheme("1.2.3", "1.2.4"),
        VersionScheme::Numeric
    );
    assert_eq!(
        infer_version_scheme("v1.2.3", "1.2.4"),
        VersionScheme::Numeric
    );
    assert_eq!(
        infer_version_scheme("1.2.3-beta", "1.2.3"),
        VersionScheme::Semver
    );
    assert_eq!(
        infer_version_scheme("2025.01.02", "2025.02.03"),
        VersionScheme::Calver
    );
    assert_eq!(version_scheme_from_label("semver"), VersionScheme::Semver);
    assert_eq!(
        version_scheme_from_label("build-id"),
        VersionScheme::BuildId
    );
    assert_eq!(version_scheme_from_label("nonsense"), VersionScheme::Unknown);
}
