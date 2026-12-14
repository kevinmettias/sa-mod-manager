//! Readme copy proposals from a package analysis, and accepting one as an install root of the imported mod.

use crate::planning::{readme_copy_install_root, ReadmeCopyInstallRoot};
use crate::workspace::append_mod_config_install_root;
use super::super::super::san_andreas_mod_ui::{
    ReadmeProposal, ReadmeProposalState, SanAndreasModUi,
};
use super::{PathBuf, import_mod_id, state_directory, validate_install_root, PackageReport, ReadmeInstruction, ReadmeAction};

impl SanAndreasModUi
{
    /// The `mod.json` for the package currently under review, if that package has
    /// been imported into the library. `None` when no package is entered.
    pub(in crate::ui) fn reviewed_mod_config_path(&self) -> Option<PathBuf>
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            return None;
        }
        let id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        return Some(
            state_directory(&self.game_root())
                .join("mods")
                .join(id)
                .join("mod.json"),
        );
    }

    /// Promote a readme "copy source -> target" proposal into a real install root
    /// on the imported mod's config. This is how a below-auto-threshold proposal
    /// (needs-review / warning) gets applied without hand-editing JSON.
    pub(in crate::ui) fn accept_readme_proposal(&mut self, proposal: &ReadmeProposal)
    {
        let Some(config_path) = self.reviewed_mod_config_path() else {
            self.status = "review a package before accepting a proposal".to_string();
            return;
        };
        if !config_path.exists()
        {
            self.status = "import this package to the library first, then accept".to_string();
            return;
        }
        let (Some(source), Some(target)) = (&proposal.source, &proposal.target) else {
            self.status = "this proposal has no concrete source and target to apply".to_string();
            return;
        };
        let game_root = self.game_root();
        let package_id = import_mod_id(&game_root, &PathBuf::from(self.inputs.import_path.trim()));
        let root = readme_copy_install_root(ReadmeCopyInstallRoot {
            source,
            target,
            package_id: &package_id,
            game_root: &game_root,
        });
        // Gate the one-click accept through the same containment check the manual
        // editor uses, so a garbled readme source cannot land an escaping path in
        // the config that only fails much later at install time.
        if let Err(err) = validate_install_root(&root)
        {
            self.record_error(err);
            return;
        }
        match append_mod_config_install_root(&config_path, &root)
        {
            Ok(true) => self.set_action_result(
                "added install root from readme",
                Ok(format!("{} -> {}", root.source, root.target)),
            ),
            Ok(false) => self.status = "that install root is already in the mod config".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}

pub(in crate::ui::actions) fn readme_proposals_from_report(report: &PackageReport) -> Vec<ReadmeProposal>
{
    // Resolve the thresholds once, then classify every instruction against them.
    let thresholds = crate::settings::ReadmeThresholds::from_settings();
    return report
        .readme_instructions
        .iter()
        .map(|instruction| readme_proposal_from_instruction(instruction, thresholds))
        .collect();
}

pub(in crate::ui::actions) fn readme_proposal_from_instruction(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposal
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    return ReadmeProposal {
        action: instruction.action.to_string(),
        proposed_install: format!("{source} -> {target}"),
        evidence: instruction.text.clone(),
        source_readme: instruction.source_readme.clone(),
        line_number: instruction.line_number,
        confidence: instruction.confidence,
        review_state: readme_proposal_state(instruction, thresholds),
        normalized_text: instruction.normalized_text.clone(),
        reasons: instruction.confidence_reasons.clone(),
        source: instruction.source.clone(),
        target: instruction.target.clone(),
    };
}

pub(in crate::ui::actions) fn readme_proposal_state(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposalState
{
    return if matches!(instruction.action, ReadmeAction::Copy) && instruction.confidence >= thresholds.auto
    {
        ReadmeProposalState::AutoSelected
    }
    else if instruction.confidence >= thresholds.review
    {
        ReadmeProposalState::NeedsReview
    }
    else
    {
        ReadmeProposalState::WarningOnly
    };
}
