//! Tests of readme proposal review states and where an accepted proposal lands.

use crate::prelude::FixtureValue;
use super::super::library::readme_proposal_from_instruction;
use crate::planning::{readme_copy_install_root, ReadmeCopyInstallRoot};
use crate::prelude::*;
use crate::ui::san_andreas_mod_ui::ReadmeProposalState;
use super::*;

pub(super) const CONFIDENCE_HIGH: f32 = 0.90;

pub(super) const CONFIDENCE_MEDIUM: f32 = 0.72;

pub(super) const CONFIDENCE_LOW: f32 = 0.40;

pub(super) const SAMPLE_LINE: usize = 8;

#[test]
fn readme_proposals_expose_confidence_review_states()
{
    // Explicit thresholds keep the classification independent of any local
    // config the developer may have set.
    let thresholds = crate::settings::ReadmeThresholds::default();
    let high = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_HIGH);
    let medium = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_MEDIUM);
    let low = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_LOW);

    assert_eq!(
        readme_proposal_from_instruction(&high, thresholds).review_state,
        ReadmeProposalState::AutoSelected
    );
    assert_eq!(
        readme_proposal_from_instruction(&medium, thresholds).review_state,
        ReadmeProposalState::NeedsReview
    );
    assert_eq!(
        readme_proposal_from_instruction(&low, thresholds).review_state,
        ReadmeProposalState::WarningOnly
    );
}

pub(super) fn test_readme_instruction(action: ReadmeAction, confidence: f32) -> ReadmeInstruction
{
    return ReadmeInstruction {
        source_readme: "README.txt".to_string(),
        line_number: SAMPLE_LINE,
        action,
        source: Some("CLEO".to_string()),
        target: Some("CLEO".to_string()),
        confidence,
        text: "Copy CLEO to CLEO.".to_string(),
        normalized_text: "copy cleo to cleo".to_string(),
        confidence_reasons: vec!["test reason".to_string()],
    };
}

#[test]
fn an_accepted_readme_proposal_lands_where_the_automatic_import_puts_it()
{
    // Accepting a proposal is meant to be indistinguishable from the same
    // instruction found automatically. It resolved targets through San
    // Andreas templates alone, so `maps -> data` became the game root
    // instead of the mod's own ModLoader folder.
    let sa = test_root("accept-readme-sa");
    fs::write(sa.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    let data = readme_copy_install_root(ReadmeCopyInstallRoot {
        source: "maps",
        target: "data",
        package_id: "p",
        game_root: &sa,
    });
    assert_eq!(data.target, format!("modloader/{}/data", crate::settings::modloader_folder_name("p")));
    let gta_v = test_root("accept-readme-gtav");
    fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    let plugins = readme_copy_install_root(ReadmeCopyInstallRoot {
        source: "Plugin",
        target: "plugins",
        package_id: "p",
        game_root: &gta_v,
    });
    assert_eq!(plugins.target, "plugins", "a GTA V plugin folder is not the game root");
    remove_directory_if_exists(&sa).fixture("the test fixture is created before this assertion reads it");
    remove_directory_if_exists(&gta_v).fixture("the test fixture is created before this assertion reads it");
}
