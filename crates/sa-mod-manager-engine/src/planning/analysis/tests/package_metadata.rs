//! Tests for the metadata a package declares about itself.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn declared_metadata_is_read_from_the_package()
{
    let root = test_root("package_metadata");
    let package = root.join("metadata.zip");
    write_zip_package(
        &package,
        &[
            (
                "fabric.mod.json",
                r#"{"id":"examplemod","name":"Example","version":"1.2.3",
                        "depends":{"fabric-api":"*"},"breaks":{"badmod":"*"}}"#,
            ),
            ("example/data.txt", "payload"),
        ],
    );

    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let [metadata] = report.package_metadata.as_slice() else {
        panic!("expected one metadata file, got {:?}", report.package_metadata);
    };
    assert_eq!(metadata.id.as_deref(), Some("examplemod"));
    assert_eq!(metadata.version.as_deref(), Some("1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(
        metadata
            .dependencies
            .iter()
            .any(|dependency| dependency.id == "fabric-api" && dependency.kind == crate::model::DeclaredDependencyKind::Requires)
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn fluffy_modinfo_metadata_is_collected()
{
    let root = test_root("fluffy_modinfo");
    fs::write(root.join("GTA5.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("dmc5-mod.zip");
    write_zip_package(
        &package,
        &[
            (
                "PinkSherry/modinfo.ini",
                "name: Pink Sherry
version: v1.0
author: Someone
screenshot: SS.png
",
            ),
            ("PinkSherry/natives/x64/test.tex", "texture"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let metadata = report
        .package_metadata
        .iter()
        .find(|metadata| metadata.format == crate::model::MetadataFormat::FluffyModinfo)
        .expect("the Fluffy modinfo is package metadata");
    assert_eq!(metadata.name.as_deref(), Some("Pink Sherry"));
    assert_eq!(metadata.version.as_deref(), Some("v1.0"));
    assert_eq!(metadata.screenshot.as_deref(), Some("SS.png"));
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
