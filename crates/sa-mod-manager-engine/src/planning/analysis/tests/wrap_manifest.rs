//! Tests for `.wrap` manifest roots, their validation, and other tools' `manifest.json` files.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn wrap_manifest_roots_are_parsed_and_preferred_over_heuristics()
{
    let root = test_root("wrap_manifest");
    let package = root.join("explicit.wrap");
    write_zip_package(
        &package,
        &[
            (
                "wrap.json",
                r#"{
                        "install_roots": [
                            {
                                "source": "files/CLEO",
                                "target": "CLEO",
                                "kind": "cleo",
                                "notes": ["declared by manifest"]
                            }
                        ]
                    }"#,
            ),
            (
                "README.txt",
                "Copy the CLEO folder to your game root. Requires CLEO.",
            ),
            ("files/CLEO/gravityfix.cs", "script"),
        ],
    );

    let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    assert_eq!(report.manifest_roots.len(), 1);
    let [document] = report.readme_documents.as_slice() else {
        panic!("expected one readme document, got {}", report.readme_documents.len());
    };
    assert!(document.text.contains("Requires CLEO"));
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "files/CLEO");
    assert_eq!(operation.target_root, root.join("CLEO"));
    assert_eq!(operation.notes, vec!["declared by manifest"]);
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn wrap_without_manifest_is_rejected()
{
    let root = test_root("wrap_missing_manifest");
    let package = root.join("missing.wrap");
    write_zip_package(&package, &[("CLEO/gravityfix.cs", "script")]);

    let err = analyze_package_error(&package, &root).to_string();

    assert!(err.contains("must contain wrap.json"));
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn wrap_manifest_validation_reports_bad_roots()
{
    let root = test_root("wrap_bad_manifest");
    let package = root.join("bad.wrap");
    write_zip_package(
        &package,
        &[(
            "wrap.json",
            r#"{
                    "install_roots": [
                        {
                            "source": "../outside",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
        )],
    );

    let err = analyze_package_error(&package, &root).to_string();

    assert!(err.contains("install_roots[0].source"));
    assert!(err.contains("relative package path"));
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn wrap_manifest_validation_requires_existing_source()
{
    let root = test_root("wrap_missing_source");
    let package = root.join("missing-source.wrap");
    write_zip_package(
        &package,
        &[(
            "wrap.json",
            r#"{
                    "install_roots": [
                        {
                            "source": "files/CLEO",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
        )],
    );

    let err = analyze_package_error(&package, &root).to_string();

    assert!(err.contains("source does not exist"));
    assert!(err.contains("files/CLEO"));
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

pub(super) fn analyze_package_error(package: &Path, root: &Path) -> AppError
{
    return analyze_package(package, root)
        .map(|_| ())
        .expect_err("test package should fail analysis");
}

#[test]
fn a_zip_carrying_another_tools_manifest_json_still_imports()
{
    // `manifest.json` is the manager's .wrap manifest name, but also a
    // common metadata file of other tools (a Thunderstore package's, for
    // one). Any package holding one had it read as a .wrap manifest and
    // was refused for declaring no install roots.
    let root = test_root("foreign_manifest_json");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("speedo.zip");
    write_zip_package(
        &package,
        &[
            ("CLEO/speedo.cs", "script"),
            ("manifest.json", r#"{"name": "Speedo", "version_number": "1.0.0", "dependencies": []}"#),
        ],
    );

    let report = analyze_package(&package, &root).fixture("a zip with a foreign manifest.json analyzes");

    let plan = plan_without_includes(&report, &root);
    assert!(
        plan.operations
            .iter()
            .any(|operation| operation.source_root.eq_ignore_ascii_case("CLEO")),
        "its content is planned as usual: {:#?}",
        describe_plan(&plan)
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}
