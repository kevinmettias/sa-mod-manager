//! `import-batch` imports the good packages of a folder and reports the ones that fail.

use std::fs;
use super::*;

#[test]
fn import_batch_imports_good_packages_and_reports_failures()
{
    let root = temp_root("import-batch");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let batch = root.join("packages");
    fs::create_dir_all(&batch).expect("create fixture");
    write_zip(&batch.join("good.zip"), &[("CLEO/thing.cs", b"content")]);
    fs::write(batch.join("bad.rar"), b"not a rar archive").expect("write fixture");
    let root_text = root.to_str().expect("path");
    let output = run_expect_failure(
        &root,
        &[
            "import-batch",
            batch.to_str().expect("path"),
            "--game",
            root_text,
        ],
    );
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(output.contains("failed:"), "{output}");
    assert!(output.contains("imported 1 of 2"), "{output}");
    let listed = run(&root, &["mod", "list", "--json", "--game", root_text]);
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("\"good\""), "{listed}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
