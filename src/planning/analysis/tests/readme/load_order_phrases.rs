//! Tests for load-after and load-before lines and the target they name.


#[test]
fn load_after_lines_name_their_target()
{
    assert_eq!(
        super::super::super::load_after_target_from_line("load after Proper Fixes."),
        Some("Proper Fixes".to_string())
    );
    assert_eq!(
        super::super::super::load_after_target_from_line("priority after 'RoSA Project Evolved'"),
        Some("RoSA Project Evolved".to_string())
    );
    assert_eq!(
        super::super::super::load_after_target_from_line("this must load after the game"),
        None
    );
    assert_eq!(super::super::super::load_after_target_from_line("load after"), None);
    assert_eq!(
        super::super::super::load_after_target_from_line("load after all other mods, then start"),
        None
    );
}

#[test]
fn load_before_lines_name_their_target()
{
    assert_eq!(
        super::super::super::load_before_target_from_line("load before Proper Fixes."),
        Some("Proper Fixes".to_string())
    );
    assert_eq!(
        super::super::super::load_before_target_from_line("priority before 'RoSA Project Evolved'"),
        Some("RoSA Project Evolved".to_string())
    );
    assert_eq!(
        super::super::super::load_before_target_from_line("this must load before the game"),
        None
    );
    assert_eq!(super::super::super::load_before_target_from_line("load before"), None);
    // A phrase inside another word is not an ordering instruction.
    assert_eq!(
        super::super::super::load_before_target_from_line("download before running the game"),
        None
    );
    assert!(!super::super::super::has_load_before_marker("download before running the game"));
    assert!(super::super::super::has_load_before_marker("this loads before the rest"));
}

#[test]
fn ordering_targets_prefer_the_marker_line()
{
    // Two adjacent ordering sentences must not bleed into one another.
    assert_eq!(
        super::super::super::load_after_target_from_contexts(
            "load after proper fixes",
            "load after proper fixes load before overlay base"
        ),
        Some("proper fixes".to_string())
    );
    // A wrapped instruction still finds its name in the paragraph.
    assert_eq!(
        super::super::super::load_after_target_from_contexts("load after", "load after wrapped target"),
        Some("wrapped target".to_string())
    );
    assert_eq!(
        super::super::super::load_before_target_from_contexts("load before overlay base", "load before overlay base"),
        Some("overlay base".to_string())
    );
}
