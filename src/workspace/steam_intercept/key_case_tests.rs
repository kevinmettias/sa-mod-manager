use super::*;
use crate::prelude::FixtureValue;

#[test]
fn a_steam_config_keyed_in_another_case_is_read_and_edited_in_place()
{
    // Steam reads its KeyValues keys without regard to case, and
    // localconfig.vdf files carry `Apps`, `valve` or a hand-written
    // `launchoptions`. The locator compared keys exactly: such a file was
    // refused ("has no apps section ... launch the game once"), or a
    // second LaunchOptions was added beside the user's own.
    let text = "\"UserLocalConfigStore\"\n{\n\t\"software\"\n\t{\n\t\t\"valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"Apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"launchoptions\"\t\t\"-windowed\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    assert_eq!(current_launch_option(text, "9480").as_deref(), Some("-windowed"));
    let edit = launch_option_edit(text, "9480", "shim -- %command%").fixture("the app is found");
    let updated = apply_edits(text, vec![edit]);
    assert_eq!(current_launch_option(&updated, "9480").as_deref(), Some("shim -- %command%"));
    assert_eq!(updated.to_ascii_lowercase().matches("launchoptions").count(), 1, "{updated}");
}
