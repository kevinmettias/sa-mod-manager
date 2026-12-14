//! Provenance records of a composed package: the manifest beside the folder and the README inside it.

use std::path::{Path, PathBuf};
use super::ComposeReport;

/// `<output>.compose.json`, beside the package folder.
pub(super) fn sibling_manifest_path(output: &Path) -> PathBuf
{
    let name = output
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "compose".to_string());
    return output.with_file_name(format!("{name}.compose.json"));
}

/// Human-readable provenance written into the composed package.
pub(super) fn provenance_readme(report: &ComposeReport) -> String
{
    let mut text = String::new();
    text.push_str("Composition provenance\n======================\n\n");
    text.push_str(&format!("profile: {}\n", report.profile));
    text.push_str(&format!("files: {}\n\n", report.files.len()));
    for file in &report.files
    {
        text.push_str(&format!("{} <- {}\n", file.target, file.mod_id));
    }
    if !report.unmatched.is_empty()
    {
        text.push_str("\nunmatched\n---------\n");
        for unmatched in &report.unmatched
        {
            text.push_str(&format!("{unmatched}\n"));
        }
    }
    text.push_str(&format!("\nmanifest: {}\n", report.manifest));
    return text;
}
