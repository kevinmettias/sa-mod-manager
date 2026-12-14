//! Unit tests of the line classifiers: credits, advice, requirement targets, clean installs, review notes and links.

use super::super::{
    ReviewNote, clean_game_requirement, external_download_url, is_provenance_credit_line,
    is_requirement_advice, requirement_target_from_raw, review_reason_note,
};

#[test]
fn asset_credit_wording_is_recognized()
{
    assert!(is_provenance_credit_line(
        "model from: forza 4, need for speed rivals"
    ));
    assert!(is_provenance_credit_line("textures are from gta v"));
    assert!(is_provenance_credit_line("converted from gta iv"));
    assert!(!is_provenance_credit_line(
        "you need openiv to install these files"
    ));
    assert!(!is_provenance_credit_line("models are included in this pack"));
}

#[test]
fn usage_advice_and_support_prose_are_not_requirements()
{
    assert!(is_requirement_advice(
        "you will need to press the key assigned to reload"
    ));
    assert!(is_requirement_advice(
        "settings_menu.ini should contain all info you need."
    ));
    assert!(is_requirement_advice(
        "if you need help or have any questions message me"
    ));
    assert!(is_requirement_advice(
        "you may need something that disables that"
    ));
    assert!(is_requirement_advice("i need to edit their animations"));
    assert!(is_requirement_advice(
        "this version does not fit languages that need ?, download the other on mixmods"
    ));
    assert!(is_requirement_advice(
        "if you have outline_highpriority_text.cs installed, you may want to uninstall it"
    ));
    assert!(is_requirement_advice(
        "to fix it, install the improved animations pack"
    ));
    assert!(is_requirement_advice(
        "your coop partner will look like he also installed this mod in-game even if he didn't install it"
    ));
    assert!(!is_requirement_advice(
        "you need openiv to install these files"
    ));
    assert!(!is_requirement_advice("you will need scripthook installed"));
}

#[test]
fn requirement_targets_name_tools_files_and_drop_state_words()
{
    assert_eq!(
        requirement_target_from_raw("You need OpenIV to install these files").as_deref(),
        Some("OpenIV")
    );
    assert_eq!(
        requirement_target_from_raw("You need gameconfig.xml for this").as_deref(),
        Some("gameconfig.xml")
    );
    assert_eq!(
        requirement_target_from_raw(
            "You'll need scripthook installed for the latest version"
        )
        .as_deref(),
        Some("scripthook")
    );
    assert_eq!(
        requirement_target_from_raw(
            "you will need to either download a custom gameconfig.xml file"
        )
        .as_deref(),
        Some("gameconfig.xml")
    );
    assert_eq!(
        requirement_target_from_raw("languages that need ?, download the other on mixmods"),
        None,
        "a redirect verb is not a named requirement"
    );
    assert_eq!(
        requirement_target_from_raw(
            "you will need to either edit the new one or download the updated custom gameconfig file by its author"
        )
        .as_deref(),
        Some("gameconfig file"),
        "an artifact named without an extension is still the target"
    );
}

#[test]
fn a_clean_game_requirement_names_the_user_install()
{
    assert_eq!(
        clean_game_requirement("you need a clean copy of gta san andreas for installation this mod").as_deref(),
        Some("clean game install")
    );
    assert_eq!(
        clean_game_requirement("requires an unmodified game").as_deref(),
        Some("clean game install")
    );
    assert_eq!(clean_game_requirement("you need openiv to install"), None);
}

#[test]
fn review_reasons_are_shown_for_non_auto_instructions()
{
    let reasons = vec![
        "install/copy verb present".to_string(),
        "source not found".to_string(),
    ];
    assert_eq!(
        review_reason_note(&reasons, ReviewNote::NeedsReview),
        " (source not found)"
    );
    assert_eq!(review_reason_note(&reasons, ReviewNote::AutoProposed), "");
    assert_eq!(review_reason_note(&[], ReviewNote::NeedsReview), "");
}

#[test]
fn external_download_links_are_found()
{
    assert_eq!(
        external_download_url(
            "install it in gta5 / mods / update",
            Some("https://example.com/gameconfig")
        )
        .as_deref(),
        Some("https://example.com/gameconfig")
    );
    assert_eq!(
        external_download_url("see https://openiv.com/ for details.", None).as_deref(),
        Some("https://openiv.com/")
    );
    assert_eq!(
        external_download_url("copy the update folder to the game root", None),
        None
    );
}
