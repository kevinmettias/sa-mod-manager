//! What a package author is told about priorities or profiles the program could
//! not work with.

use super::*;
use crate::prelude::FixtureValue;

fn runtime(text: &str) -> toml::Table
{
    return toml::from_str(text).fixture("a runtime table");
}

const PROFILES: &str = "config_file = \"crates.ini\"\n[profiles]\ndefault = \"Main\"\nmanaged_prefix = \"OWN_\"\n\
    section_prefix = \"{profile}/\"\nrule_sections = [\"Order\"]\n";

#[test]
fn a_default_priority_outside_the_scale_is_refused()
{
    let refused = |text: &str| return parse_priorities(&runtime(text)).expect_err("the scale is refused");

    assert!(refused("priorities = { default = 60, limit = 40 }").contains("from 1 to the `limit` 40"));
    assert!(refused("priorities = { default = 0, limit = 40 }").contains("from 1 to the `limit` 40"));
    assert!(refused("priorities = { default = 1, limit = 1 }").contains("must be 2 or more"));
    assert!(refused("priorities = { default = 20 }").contains("`limit` must be a whole number"));
    assert!(refused("priorities = { default = 20, limit = 40, step = 1 }").contains("step"));
    let scale = parse_priorities(&runtime("priorities = { default = 20, limit = 40 }")).fixture("a usable scale");
    assert_eq!(scale, RuntimePriorityScale { default: 20, limit: 40 });
}

#[test]
fn profiles_the_program_could_not_write_or_choose_are_refused()
{
    let refused = |text: &str| return parse_profiles(&runtime(text)).expect_err("the profiles are refused");

    let kept = parse_profiles(&runtime(PROFILES)).fixture("usable profiles").fixture("the runtime has profiles");
    assert_eq!(kept.section_prefix_of("Night"), "Night/");
    assert_eq!(kept.launch_argument, None, "a loader may take its profile from the config alone");
    let no_config = PROFILES.replace("config_file = \"crates.ini\"\n", "");
    assert!(refused(&no_config).contains("`config_file`"));
    assert!(refused(&PROFILES.replace("{profile}/", "Night/")).contains("must contain `{profile}`"));
    assert!(refused(&PROFILES.replace("[\"Order\"]", "[]")).contains("`rule_sections`"));
    let only_exclusive = format!("{PROFILES}exclusive_arguments = [\"-plain\"]\n");
    assert!(refused(&only_exclusive).contains("`launch_argument`"));
}
