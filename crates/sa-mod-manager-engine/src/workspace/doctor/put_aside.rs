//! The findings that the user put aside: known, and not to be told again. One comes
//! back by itself as soon as it says something else, as after the next crash.

use super::{DoctorReport, Finding, Severity, summarize_findings};
use crate::prelude::*;
use crate::workspace::content_identity::sha256_bytes;

#[derive(Default, Serialize, serde::Deserialize)]
struct PutAsideFile
{
    version: u32,
    findings: Vec<KnownFinding>,
}

/// One finding as it was when it was put aside.
#[derive(Clone, Serialize, serde::Deserialize)]
struct KnownFinding
{
    id: String,
    /// For whoever reads the file.
    title: String,
    digest: String,
}

fn path_of(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("health-put-aside.json");
}

fn known(game_root: &Path) -> Vec<KnownFinding>
{
    let Ok(text) = read_capped(&path_of(game_root), MAX_CONTROL_FILE_BYTES) else
    {
        return Vec::new();
    };
    return serde_json::from_str::<PutAsideFile>(&text).map(|file| return file.findings).unwrap_or_default();
}

/// Everything the finding says.
fn digest(finding: &Finding) -> String
{
    let mut said = [finding.id.as_str(), &finding.title, &finding.detail].join("\u{0}");
    for line in &finding.evidence
    {
        said.push('\u{0}');
        said.push_str(line);
    }
    return sha256_bytes(said.as_bytes());
}

/// Mark what the user put aside. An error is always told: with one the game or its
/// mods do not work.
pub(super) fn mark_put_aside(game_root: &Path, findings: &mut [Finding])
{
    let known: BTreeSet<String> = known(game_root).into_iter().map(|known| return known.digest).collect();
    if known.is_empty()
    {
        return;
    }
    for finding in findings.iter_mut().filter(|finding| return finding.severity != Severity::Error)
    {
        if known.contains(&digest(finding))
        {
            finding.put_aside = true;
            finding.suppressed = true;
        }
    }
}

impl DoctorReport
{
    /// Put the finding at `place` aside, or bring it back, now and for the next checks.
    pub fn put_aside(&mut self, game_root: &Path, place: usize, is_aside: bool) -> Result<(), AppError>
    {
        let Some(finding) = self.findings.get_mut(place) else
        {
            return Ok(());
        };
        if finding.severity == Severity::Error
        {
            return Err(AppError::Usage("an error cannot be put aside".to_string()));
        }
        let digest = digest(finding);
        let mut findings = known(game_root);
        findings.retain(|known| return known.digest != digest);
        if is_aside
        {
            findings.push(KnownFinding { id: finding.id.clone(), title: finding.title.clone(), digest });
        }
        write(game_root, findings)?;
        finding.put_aside = is_aside;
        finding.suppressed = is_aside;
        self.summary = summarize_findings(&self.findings);
        return Ok(());
    }
}

fn write(game_root: &Path, findings: Vec<KnownFinding>) -> Result<(), AppError>
{
    // domain-vocabulary: allow: stable key of a state write
    before_game_state_write(game_root, "health-put-aside", StateWriteKind::Routine)?;
    let path = path_of(game_root);
    crate::reporting::ensure_store_replaceable::<PutAsideFile>(&path, MAX_CONTROL_FILE_BYTES, "findings that were put aside")?;
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent).with_context(|| format!("create the state folder {}", parent.display()))?;
    }
    let mut text = serde_json::to_string_pretty(&PutAsideFile { version: 1, findings })
        .map_err(|error| return AppError::Usage(format!("serialize the findings that were put aside: {error}")))?;
    text.push('\n');
    return write_text_atomic(&path, &text).with_context(|| format!("write the findings that were put aside {}", path.display()));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::FindingDraft;
    use crate::test_support::{FixtureValue, test_fixture_root};

    fn found(detail: &str) -> Vec<Finding>
    {
        let mut findings = Vec::new();
        FindingDraft::new("run", "run.failed", Severity::Warning, "The last run ended with an error").detail(detail).push(&mut findings);
        FindingDraft::new("package", "package.exe", Severity::Error, "The program is missing").push(&mut findings);
        return findings;
    }

    #[test]
    fn a_finding_stays_aside_until_it_says_something_else()
    {
        let root = test_fixture_root("doctor-put-aside");
        fs::create_dir_all(&root).fixture("create the game folder");
        let mut report = crate::workspace::collect_doctor_report(&root).fixture("the game is checked");
        report.findings = found("run 1");
        report.put_aside(&root, 0, true).fixture("it is put aside");
        assert_eq!((report.summary.errors, report.summary.warnings), (1, 0));
        assert!(report.put_aside(&root, 1, true).is_err(), "an error is always told");

        let marked = |detail: &str| {
            let mut findings = found(detail);
            mark_put_aside(&root, &mut findings);
            return findings.iter().map(|finding| return finding.suppressed && finding.put_aside).collect::<Vec<_>>();
        };
        assert_eq!(marked("run 1"), [true, false]);
        assert_eq!(marked("run 2"), [false, false], "the next crash is told");
        report.put_aside(&root, 0, false).fixture("it is told again");
        assert_eq!(marked("run 1"), [false, false]);
        assert_eq!(report.summary.warnings, 1);
        fs::remove_dir_all(root).fixture("remove the game folder");
    }
}
