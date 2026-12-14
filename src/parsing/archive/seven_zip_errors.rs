//! Error messages for a missing 7-Zip and for its failed listings and extractions.

use super::{Path, AppError, archive_password};

pub(super) const MAX_LINE_CHARS: usize = 200;

pub(crate) fn missing_7zip_error_for_package(package: &Path) -> AppError
{
    return AppError::Tool(seven_zip_missing_message(&package.display().to_string()));
}

/// Build a "7-Zip failed to list" error, keeping 7-Zip's own reason (from its
/// stderr) so a corrupt archive is diagnosable instead of collapsing to a
/// generic line. Pass an empty slice when no stderr was captured.
pub(crate) fn list_archive_failed_error_detail(package: &Path, stderr: &[u8]) -> AppError
{
    return AppError::Tool(format!(
        "7-Zip failed to list {}{}",
        package.display(),
        stderr_snippet(&String::from_utf8_lossy(stderr))
    ));
}

/// A compact, single-line tail of a tool's stderr for use in an error message:
/// the last non-empty line, length-capped, so we keep the diagnostic without
/// dumping a multi-line banner.
pub(super) fn stderr_snippet(text: &str) -> String
{
    return match text.lines().rev().find(|line| !line.trim().is_empty())
    {
        Some(line) => {
            let capped: String = line.trim().chars().take(MAX_LINE_CHARS).collect();
            format!(": {capped}")
        }
        None => String::new(),
    };
}

pub(super) fn seven_zip_extract_error(package: &Path, stderr: &[u8]) -> AppError
{
    let text = String::from_utf8_lossy(stderr);
    let lower = text.to_ascii_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("wrong password") || lower.contains("password") || lower.contains("encrypted")
    {
        let guidance = if archive_password().is_some()
        {
            "the supplied password did not open it; check --password-file or --password-env"
        }
        else
        {
            "re-run with --password-file <path> or --password-env <VAR> (the password is never stored)"
        };
        return AppError::Tool(format!(
            "7-Zip could not extract {}: it is password-protected ({guidance})",
            package.display()
        ));
    }
    // Keep 7-Zip's own reason instead of collapsing every failure to a generic
    // line, so a genuinely corrupt archive is diagnosable.
    return AppError::Tool(format!(
        "7-Zip failed to extract {}{}",
        package.display(),
        stderr_snippet(&text)
    ));
}

pub(super) fn seven_zip_missing_message(package: &str) -> String
{
    return format!(
        "7-Zip was not found for {package}. Native .zip and .wrap packages work without 7-Zip; .7z and .rar need 7-Zip, 7zz, or 7za on PATH, or set SA_MOD_MANAGER_7Z to a portable 7-Zip executable."
    );
}
