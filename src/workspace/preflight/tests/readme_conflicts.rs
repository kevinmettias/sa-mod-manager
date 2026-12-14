//! Tests for matching a readme's incompatibility lines against the other enabled mods.

use super::super::readme_conflicts::{EnabledModFacts, conflict_match_text, has_readme_conflict_name};

#[test]
fn readme_conflict_names_match_whole_distinctive_tokens()
{
    let owner = EnabledModFacts {
        id: "some_owner".to_string(),
        name: None,
        conflicts: Vec::new(),
    };
    let enb = EnabledModFacts {
        id: "1464389030_simple_enb1.2by_danvsw".to_string(),
        name: Some("Simple ENB".to_string()),
        conflicts: Vec::new(),
    };
    // "ENB" alone is generic vocabulary; it must not accuse every ENB mod.
    assert!(!has_readme_conflict_name("any other enb preset", &enb, &owner));

    let fusion = EnabledModFacts {
        id: "gtaiv.eflc.fusionfix-v5.1.2".to_string(),
        name: Some("FusionFix".to_string()),
        conflicts: Vec::new(),
    };
    assert!(has_readme_conflict_name(
        "-latest fusionfix version with color filters and new graphic settings",
        &fusion,
        &owner
    ));
    assert!(!has_readme_conflict_name("-dxvk, dxwrapper, wined3d", &fusion, &owner));

    let dxvk = EnabledModFacts {
        id: "stutter_and_low_fps_fix_dxvk_2.3_stable".to_string(),
        name: None,
        conflicts: Vec::new(),
    };
    assert!(has_readme_conflict_name("-dxvk, dxwrapper", &dxvk, &owner));
}

#[test]
fn a_warning_rule_names_its_object_not_the_bullet()
{
    let warning_entry = "* Nude Mod — ## WARNING Incompatible with German version!";
    assert_eq!(
        conflict_match_text(warning_entry),
        "## WARNING Incompatible with German version!",
        "a warning rule describes the bullet, so only its object can name a mod"
    );
    let list_entry = "-DXVK — These mods are NOT compatible with this preset:";
    assert_eq!(
        conflict_match_text(list_entry),
        list_entry,
        "a list rule keeps the bullet as the named target"
    );
    let plain = "Incompatible with FusionFix";
    assert_eq!(conflict_match_text(plain), plain);

    let owner = EnabledModFacts {
        id: "gentlemen_of_the_row".to_string(),
        name: None,
        conflicts: Vec::new(),
    };
    let stand_alone = EnabledModFacts {
        id: "sr2_female_nude_standalone_1-1-1558318499".to_string(),
        name: None,
        conflicts: Vec::new(),
    };
    let german = EnabledModFacts {
        id: "german_version_patch".to_string(),
        name: None,
        conflicts: Vec::new(),
    };
    let line = conflict_match_text(warning_entry).to_ascii_lowercase();
    assert!(!has_readme_conflict_name(&line, &stand_alone, &owner));
    assert!(has_readme_conflict_name(&line, &german, &owner));
}

#[test]
fn an_incompatibility_line_does_not_accuse_by_ordinary_prose_or_subject()
{
    let storyline = EnabledModFacts {
        id: "storyline_improvement-2952-v1-1766614258".to_string(),
        name: Some("Storyline Improvement".to_string()),
        conflicts: Vec::new(),
    };
    let first_person = EnabledModFacts {
        id: "first_person_mod_fixed".to_string(),
        name: Some("First Person Mod Fixed".to_string()),
        conflicts: Vec::new(),
    };
    let hd_cj = EnabledModFacts {
        id: "hd_carl_johnson_main_file-2483-latest-1584399292".to_string(),
        name: Some("HD Carl Johnson".to_string()),
        conflicts: Vec::new(),
    };
    // "for the first time" and "main.scm" are prose and payload vocabulary,
    // not names of the mods in the profile.
    let line = "of course it is not compatible with other mods that replace the main.scm and script.img files. always start a new game if you will use this mod for the first time.";
    assert!(!has_readme_conflict_name(line, &first_person, &storyline));
    assert!(!has_readme_conflict_name(line, &hd_cj, &storyline));

    // The author's own mod name is the sentence subject: "RoSA is not
    // compatible with servers ..." is not an accusation of the RoSA family.
    let rosa = EnabledModFacts {
        id: "rosa_evolved_june".to_string(),
        name: Some("RoSA Evolved".to_string()),
        conflicts: Vec::new(),
    };
    let local_rosa = EnabledModFacts {
        id: "local_rosa_project_evolved".to_string(),
        name: Some("RoSA Project Evolved".to_string()),
        conflicts: Vec::new(),
    };
    let proper_fixes = EnabledModFacts {
        id: "proper_fixes_for_rosa_evolved".to_string(),
        name: Some("Proper Fixes for RoSA Evolved".to_string()),
        conflicts: Vec::new(),
    };
    let server_line =
        "rosa is not compatible with servers that heavily modify the map, usually servers with custom launchers.";
    assert!(!has_readme_conflict_name(server_line, &local_rosa, &rosa));
    assert!(!has_readme_conflict_name(server_line, &proper_fixes, &rosa));
}
