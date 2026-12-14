//! Tests that nested archives are unpacked, removed, and never overwrite one another or the outer package.

use zip::write::SimpleFileOptions;
use crate::prelude::FixtureValue;
use super::super::extract_archive_to_directory;
use crate::prelude::*;
use super::*;

#[test]
fn nested_archives_are_recursively_extracted_and_removed()
{
    let root = test_root("zip_nested");
    let mut inner_bytes = Vec::new();
    {
        let mut inner = zip::ZipWriter::new(io::Cursor::new(&mut inner_bytes));
        inner
            .start_file("modloader/inner.txt", SimpleFileOptions::default())
            .fixture("the test fixture is created before this assertion reads it");
        inner.write_all(b"nested payload").fixture("the test fixture is created before this assertion reads it");
        inner.finish().fixture("the test fixture is created before this assertion reads it");
    }

    let package = root.join("outer.zip");
    {
        let file = fs::File::create(&package).fixture("the test fixture is created before this assertion reads it");
        let mut outer = zip::ZipWriter::new(file);
        outer
            .start_file("outer.txt", SimpleFileOptions::default())
            .fixture("the test fixture is created before this assertion reads it");
        outer.write_all(b"outer payload").fixture("the test fixture is created before this assertion reads it");
        outer
            .start_file("inner.zip", SimpleFileOptions::default())
            .fixture("the test fixture is created before this assertion reads it");
        outer.write_all(&inner_bytes).fixture("the test fixture is created before this assertion reads it");
        outer.finish().fixture("the test fixture is created before this assertion reads it");
    }

    let target = root.join("out");
    extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

    assert!(target.join("outer.txt").exists());
    assert!(target.join("modloader").join("inner.txt").exists());
    assert!(!target.join("inner.zip").exists());
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn sibling_nested_archives_do_not_overwrite_each_other()
{
    // `HD.zip` and `SD.zip` are alternatives with the same paths. Both
    // were extracted into one folder, so only the last one's file
    // survived and the choice between them was lost.
    let root = test_root("zip_nested_siblings");
    let hd = zip_bytes(&[("modloader/Car/vehicles.txd", b"hd")]);
    let sd = zip_bytes(&[("modloader/Car/vehicles.txd", b"sd")]);
    let package = root.join("outer.zip");
    let outer = zip_bytes(&[("HD.zip", &hd), ("SD.zip", &sd)]);
    fs::write(&package, outer).fixture("write package");

    let target = root.join("out");
    extract_archive_to_directory(&package, &target).fixture("extract");

    let car = |variant: &str| {
        return fs::read(target.join(variant).join("modloader").join("Car").join("vehicles.txd"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|err| panic!("{variant} variant survives: {err}"));
    };
    assert_eq!(car("HD"), b"hd");
    assert_eq!(car("SD"), b"sd");
    assert!(!target.join("HD.zip").exists() && !target.join("SD.zip").exists());
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_nested_archive_never_overwrites_a_file_of_the_outer_package()
{
    let root = test_root("zip_nested_overlap");
    let inner = zip_bytes(&[("readme.txt", b"inner readme"), ("modloader/m/a.dff", b"a")]);
    let package = root.join("outer.zip");
    let outer = zip_bytes(&[("readme.txt", b"outer readme"), ("Payload.zip", &inner)]);
    fs::write(&package, outer).fixture("write package");

    let target = root.join("out");
    extract_archive_to_directory(&package, &target).fixture("extract");

    assert_eq!(
        fs::read(target.join("readme.txt")).fixture("read outer readme"),
        b"outer readme",
        "the outer package's own file is untouched"
    );
    assert_eq!(
        fs::read(target.join("Payload").join("readme.txt")).fixture("read inner readme"),
        b"inner readme",
        "the colliding archive keeps its content in its own folder"
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}
