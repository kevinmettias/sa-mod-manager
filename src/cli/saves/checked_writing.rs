//! What every command that changes a save has in common: `--dry-run` shows what
//! would change and what stands against it, and `--accept-risk` names a risky
//! change that is to be written all the same.

use crate::capabilities::progress::{ChangeFinding, ChangedItem, FindingLevel};
use crate::prelude::{AppError, PathBuf, Serialize};
use crate::workspace::save_editing::change_plan::{ChangePlan, ChangeRequest, Consent, unagreed};
use crate::workspace::save_editing::edit::{LayoutEditChange, LayoutPatchOptions, shortened};
use super::fields::{PatchSummary, print_patch_summary, summarize_layout_report};
use super::{print_json_report, usage_error};

/// The two options, as they stand on the command line.
#[derive(Default)]
pub(super) struct WriteChecks
{
    accepted: Vec<String>,
    pub(super) is_dry_run: bool,
}

impl WriteChecks
{
    /// Take `argument` when it is one of the two, with its value from `rest`.
    pub(super) fn take(&mut self, argument: &str, rest: &mut impl Iterator<Item = String>) -> Result<bool, AppError>
    {
        match argument
        {
            "--dry-run" => self.is_dry_run = true,
            "--accept-risk" =>
            {
                let name = rest.next().filter(|name| return !name.starts_with('-'));
                let name = name.ok_or_else(|| {
                    return usage_error("--accept-risk needs the name of a risky change, as --dry-run shows it in brackets");
                })?;
                self.accepted.push(name);
            }
            _ => return Ok(false),
        }
        return Ok(true);
    }

    pub(super) fn consent(&self) -> Consent
    {
        return Consent::to(self.accepted.iter().cloned());
    }

    /// Refuse what is risky and was not named, and say how to name it.
    pub(super) fn require(&self, findings: &[ChangeFinding]) -> Result<(), AppError>
    {
        let consent = self.consent();
        if findings.iter().any(|finding| return finding.level == FindingLevel::Stops)
        {
            return crate::workspace::save_editing::change_plan::require_agreement(findings, &consent);
        }
        let open: Vec<String> = unagreed(findings, &consent)
            .into_iter()
            .map(|finding| return format!("\n- {}: {}\n  to write it all the same: --accept-risk {}", finding.what, finding.why.join(" "), quoted(&finding.id)))
            .collect();
        if open.is_empty()
        {
            return Ok(());
        }
        return Err(AppError::Usage(format!(
            "nothing was written, because this can break the save or the game:{}\n--dry-run shows the whole change",
            open.concat()
        )));
    }
}

/// An id as it can be typed: some shells take `[` and `*` for themselves.
fn quoted(id: &str) -> String
{
    let is_plain = id.chars().all(|letter| return letter.is_ascii_alphanumeric() || "/._-:".contains(letter));
    return if is_plain { id.to_string() } else { format!("\"{id}\"") };
}

/// Where a changed save goes, as the command line says it.
#[derive(Default)]
pub(super) struct WriteTo
{
    pub(super) output: Option<PathBuf>,
    pub(super) backup_dir: Option<PathBuf>,
    pub(super) game: Option<PathBuf>,
}

/// What a command did, or would do.
pub(super) enum Outcome
{
    Written(PatchSummary),
    Looked(Preview),
}

impl Outcome
{
    /// The same with something more to say.
    pub(super) fn with_notes(mut self, more: Vec<String>) -> Self
    {
        match &mut self
        {
            Self::Written(summary) => summary.notes.extend(more),
            Self::Looked(preview) => preview.notes.extend(more),
        }
        return self;
    }

    pub(super) fn print(&self, json: bool) -> Result<(), AppError>
    {
        return match self
        {
            Self::Written(summary) => print_patch_summary(summary, json),
            Self::Looked(preview) if json => print_json_report(preview),
            Self::Looked(preview) =>
            {
                preview.print();
                Ok(())
            }
        };
    }
}

impl Serialize for Outcome
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        return match self
        {
            Self::Written(summary) => summary.serialize(serializer),
            Self::Looked(preview) => preview.serialize(serializer),
        };
    }
}

/// A change that was only looked at.
#[derive(Serialize)]
pub(super) struct Preview
{
    dry_run: bool,
    source: String,
    /// Whether it could be written, with a word for everything risky.
    can_be_written: bool,
    changes: Vec<LayoutEditChange>,
    items: Vec<ChangedItem>,
    findings: Vec<ChangeFinding>,
    notes: Vec<String>,
}

impl Preview
{
    fn of(source: String, plan: ChangePlan) -> Self
    {
        return Self {
            dry_run: true,
            source,
            can_be_written: !plan.is_stopped(),
            changes: plan.fields,
            items: plan.items,
            findings: plan.findings,
            notes: plan.notes,
        };
    }

    fn print(&self)
    {
        println!("dry run, nothing is written: {}", self.source);
        for change in &self.changes
        {
            println!("  {}: {} -> {}", change.address, change.old, change.new);
        }
        for item in &self.items
        {
            println!("  {}: {} -> {}", item.category, item.name, if item.is_done { "done" } else { "not done" });
        }
        print_findings(&self.findings);
        for note in &self.notes
        {
            println!("note: {note}");
        }
        println!("can be written: {}", if self.can_be_written { "yes" } else { "no" });
    }
}

pub(super) fn print_findings(findings: &[ChangeFinding])
{
    for line in finding_lines(findings)
    {
        println!("{line}");
    }
}

/// One line for each finding, with the name that `--accept-risk` takes. Nobody has to name a
/// note, so those that say the same share a line.
fn finding_lines(findings: &[ChangeFinding]) -> Vec<String>
{
    let mut told: Vec<(&ChangeFinding, Vec<&str>)> = Vec::new();
    for finding in findings
    {
        let same = told.iter_mut().find(|(first, _)| {
            return finding.level == FindingLevel::Note && first.level == finding.level && first.why == finding.why;
        });
        match same
        {
            Some((_, changes)) => changes.push(&finding.what),
            None => told.push((finding, vec![&finding.what])),
        }
    }
    return told
        .into_iter()
        .map(|(finding, changes)| {
            let level = match finding.level
            {
                FindingLevel::Stops => "STOPS",
                FindingLevel::Risky => "RISKY",
                FindingLevel::Note => "note",
            };
            let why = finding.why.join(" ");
            return match changes.len()
            {
                1 => format!("{level}: {} [{}]: {why}", finding.what, finding.id),
                count => format!("{level}: {count} changes ({}): {why}", shortened(&changes)),
            };
        })
        .collect();
}

/// Look at a change or make it, as the options of the command say.
pub(super) fn change_save(request: &ChangeRequest<'_>, checks: &WriteChecks, to: WriteTo) -> Result<Outcome, AppError>
{
    if checks.is_dry_run
    {
        let plan = ChangePlan::for_review(request)?;
        plan.require_a_change()?;
        return Ok(Outcome::Looked(Preview::of(request.opened.place(), plan)));
    }
    let plan = ChangePlan::of(request)?;
    checks.require(&plan.findings)?;
    let options = LayoutPatchOptions { output: to.output, backup_dir: to.backup_dir, game: to.game, consent: checks.consent() };
    return Ok(Outcome::Written(summarize_layout_report(plan.write(request, &options)?)));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn finding(level: FindingLevel, id: &str) -> ChangeFinding
    {
        return ChangeFinding { level, id: id.to_string(), what: "Races: One".to_string(), why: vec!["Too early.".to_string()] };
    }

    fn checks(arguments: &[&str]) -> WriteChecks
    {
        let mut checks = WriteChecks::default();
        let mut rest = arguments.iter().map(|argument| return (*argument).to_string());
        while let Some(argument) = rest.next()
        {
            assert!(checks.take(&argument, &mut rest).expect("an option of the command"), "{argument}");
        }
        return checks;
    }

    #[test]
    fn a_risky_change_is_written_only_when_it_is_named()
    {
        let findings = [finding(FindingLevel::Risky, "races/one"), finding(FindingLevel::Note, "races/two")];
        let refused = checks(&[]).require(&findings).expect_err("nobody agreed").to_string();
        assert!(refused.contains("--accept-risk races/one") && !refused.contains("races/two"), "{refused}");
        for name in ["races/one", "races:one", "races/*", "*/one"]
        {
            checks(&["--accept-risk", name]).require(&findings).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        for name in ["races/two", "*", "races", "*/*"]
        {
            assert!(checks(&["--accept-risk", name]).require(&findings).is_err(), "{name} does not name it");
        }
    }

    #[test]
    fn notes_that_say_the_same_share_a_line_and_risks_keep_their_names()
    {
        let note = |id: &str| return finding(FindingLevel::Note, id);
        let lines = finding_lines(&[note("races/one"), finding(FindingLevel::Risky, "races/two"), note("races/three"), finding(FindingLevel::Risky, "races/four")]);
        assert_eq!(
            lines,
            [
                "note: 2 changes (Races: One, Races: One): Too early.",
                "RISKY: Races: One [races/two]: Too early.",
                "RISKY: Races: One [races/four]: Too early.",
            ]
        );
        assert_eq!(finding_lines(&[note("races/one")]), ["note: Races: One [races/one]: Too early."]);
    }

    #[test]
    fn what_stops_a_change_cannot_be_agreed_to()
    {
        let refused = checks(&["--accept-risk", "races/one"]).require(&[finding(FindingLevel::Stops, "races/one")]);
        assert!(refused.expect_err("it stops").to_string().contains("must not be done"));
        assert!(WriteChecks::default().take("--accept-risk", &mut std::iter::empty()).is_err());
    }
}
