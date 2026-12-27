use super::super::{SaveLayout, parse_save_layout};
use super::*;

/// A player with cash in cents, a health that knows its bounds, three weapons
/// and a byte of flags. Byte 0 says which game of the series the save is of.
const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { name_glob = "*.demo" }
endian = "little"

[[format.field]]
path = "game"
at = 0
type = "u8"

[[format.field]]
path = "player.health"
at = 1
type = "u8"
confidence = "verified"
edit = { min = 0, max = 200 }

[[format.field]]
path = "player.cash"
at = 4
type = "i32"
scale = 0.01
confidence = "verified"
edit = { min = 0, max = 2000000 }

[[format.field]]
path = "player.speed"
at = 8
type = "f32"
confidence = "documented"
edit = { min = 0, max = 1.3 }

[[format.field]]
path = "player.guess"
at = 12
type = "u8"
confidence = "inferred"
edit = { min = 0, max = 9 }

[[format.array]]
path = "weapons"
at = 16
count = 3
element = { fields = [
    { path = "kind", at = 0, type = "u8" },
    { path = "ammo", at = 1, type = "u16", confidence = "verified", edit = { min = 0, max = 500 } },
] }

[[format.array]]
path = "shops"
at = 25
count = 1
element = { fields = [
    { path = "north", at = 0, type = "bits", bit_offset = 0, bit_count = 1, confidence = "verified", edit = { min = 0, max = 1 } },
    { path = "south", at = 0, type = "bits", bit_offset = 1, bit_count = 1, confidence = "verified", edit = { min = 0, max = 1 } },
    { path = "rest", at = 0, type = "bits", bit_offset = 2, bit_count = 6 },
] }

[[format.array]]
path = "found"
at = 26
count = 2
element = { type = "bool8", confidence = "verified", edit = { min = 0, max = 1 } }
"#;

fn with_presets(presets: &str) -> Result<SaveLayout, AppError>
{
    return parse_save_layout(&format!("{LAYOUT}\n{presets}"));
}

fn preset(set: &str) -> String
{
    return format!("[[format.preset]]\nid = \"one\"\nname = \"One\"\ndescription = \"Sets it.\"\nset = [{set}]\n");
}

fn demo_save() -> Vec<u8>
{
    let mut bytes = vec![0u8; 28];
    let speed = 1.3_f32.to_le_bytes();
    // Game 2, health 50, 25.00 in cash, and weapons with 10, 500 and 65535 rounds.
    for (at, value) in [(0, &[2u8, 50][..]), (4, &[0xC4, 0x09]), (8, &speed), (17, &[10, 0]), (20, &[0xF4, 0x01]), (23, &[0xFF, 0xFF]), (25, &[0b0000_0101])]
    {
        for (slot, value) in bytes.iter_mut().skip(at).zip(value)
        {
            *slot = *value;
        }
    }
    return bytes;
}

fn fitted(presets: &str) -> Vec<FittedPreset>
{
    let layout = with_presets(presets).expect("the presets are accepted");
    let format = layout.match_file("a.demo", 28).expect("the format matches");
    let save = format.interpret(&demo_save()).expect("the save is read");
    return format.presets_for(&save).expect("the presets fit");
}

/// What the preset changes in the save as it is.
fn left_to_do(preset: &FittedPreset) -> Vec<(String, String)>
{
    let changes = preset.changes(|_| return None);
    return changes.iter().map(|change| return (change.address.to_string(), change.value.unwrap_or("(as it was)").to_string())).collect();
}

fn unproven(preset: &FittedPreset) -> Vec<&str>
{
    let changes = preset.changes(|_| return None);
    return changes.iter().filter(|change| return change.is_unproven).map(|change| return change.address).collect();
}

fn edits(set: &str) -> Vec<(String, String)>
{
    return left_to_do(&fitted(&preset(set)).pop().expect("the preset is offered"));
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)>
{
    return expected.iter().map(|(path, value)| return ((*path).to_string(), (*value).to_string())).collect();
}

fn refusal(presets: &str) -> String
{
    return with_presets(presets).expect_err("the preset is refused").to_string();
}

#[test]
fn a_preset_sets_a_value_as_the_editor_shows_it()
{
    assert_eq!(edits("{ field = \"player.cash\", to = 1000 }"), pairs(&[("player.cash", "1000")]));
    assert_eq!(edits("{ field = \"player.health\", to = 0 }"), pairs(&[("player.health", "0")]));
    assert_eq!(edits("{ field = \"player.speed\", to = 0.5 }"), pairs(&[("player.speed", "0.5")]));
    assert_eq!(edits("{ field = \"found[1]\", to = 1 }"), pairs(&[("found[1]", "true")]));
}

#[test]
fn max_is_the_fields_own_and_lowers_nothing()
{
    let to_max = "{ field = \"player.*\", to = \"max\" }, { field = \"weapons[*].ammo\", to = \"max\" }";
    assert_eq!(
        edits(to_max),
        pairs(&[("player.health", "200"), ("player.cash", "20000.00"), ("weapons[0].ammo", "500")]),
        "the speed and the second weapon are at the most already, and the third has more"
    );
}

#[test]
fn a_preset_names_the_fields_it_writes_that_are_only_documented()
{
    let mut offered = fitted(&preset("{ field = \"player.*\", to = 0 }"));
    let offered = offered.pop().expect("the preset is offered");
    assert_eq!(left_to_do(&offered).len(), 3);
    assert_eq!(unproven(&offered), ["player.speed"]);
    let unchanged = fitted(&preset("{ field = \"player.*\", to = \"max\" }"));
    assert!(unchanged.iter().all(|preset| return unproven(preset).is_empty()), "the speed is not written");
}

#[test]
fn at_least_leaves_what_is_higher()
{
    assert_eq!(edits("{ field = \"player.health\", at_least = 40 }"), Vec::new());
    assert_eq!(edits("{ field = \"player.health\", at_least = 60 }"), pairs(&[("player.health", "60")]));
}

#[test]
fn a_pattern_takes_the_fields_of_an_array_that_can_be_edited()
{
    assert_eq!(edits("{ field = \"shops[*].*\", to = true }"), pairs(&[("shops[0].south", "1")]));
    assert_eq!(edits("{ field = \"found[*]\", to = true }"), pairs(&[("found[0]", "true"), ("found[1]", "true")]));
    let but_one = "{ field = \"weapons[*].ammo\", to = 7 }, { field = \"weapons[1].ammo\", to = 8 }";
    assert_eq!(
        edits(but_one),
        pairs(&[("weapons[0].ammo", "7"), ("weapons[1].ammo", "8")]),
        "the later entry wins, and rounds without end stay"
    );
}

#[test]
fn a_preset_is_offered_only_to_a_save_it_is_for()
{
    let set = "set = [{ field = \"player.health\", to = \"max\" }]";
    let of_game = |game: u8| {
        return format!(
            "[[format.preset]]\nid = \"game-{game}\"\nname = \"Health\"\ndescription = \"Full.\"\nwhen = {{ field = \"game\", equals = {game} }}\n{set}\n"
        );
    };
    let offered = fitted(&format!("{}{}", of_game(1), of_game(2)));
    assert_eq!(offered.iter().map(|preset| return preset.text.id.as_str()).collect::<Vec<_>>(), ["game-2"]);

    assert!(fitted(&preset("{ field = \"weapons[9].ammo\", to = 1 }")).is_empty(), "the save has three weapons");
    let done = fitted(&preset("{ field = \"player.health\", to = 50 }"));
    assert!(done.first().is_some_and(|preset| return left_to_do(preset).is_empty()), "offered, with nothing left to do");
    let endless = preset("{ field = \"weapons[2].ammo\", to = \"max\" }");
    assert!(fitted(&endless).is_empty(), "65535 rounds are more than the field takes, so they mean something else");
}

#[test]
fn a_preset_for_what_cannot_be_edited_is_refused()
{
    for (set, reason) in [
        ("{ field = \"game\", to = 1 }", "`game` is read-only"),
        ("{ field = \"player.guess\", to = 1 }", "`player.guess` is read-only"),
        ("{ field = \"shops[*].rest\", to = 1 }", "`shops[*].rest` is read-only"),
        ("{ field = \"player.healht\", to = 1 }", "is no field of this format"),
        ("{ field = \"weapons[*]\", to = 1 }", "such as `weapons[*].kind`"),
        ("{ field = \"weapons\", to = 1 }", "such as `weapons[*].kind`"),
    ]
    {
        let message = refusal(&preset(set));
        assert!(message.contains("format `demo`: preset `one`") && message.contains(reason), "{set}: {message}");
    }
}

#[test]
fn a_preset_with_a_value_the_field_does_not_take_is_refused()
{
    for (set, reason) in [
        ("{ field = \"player.health\", to = 201 }", "above the edit maximum 200"),
        ("{ field = \"player.cash\", to = 20001 }", "above the edit maximum"),
        ("{ field = \"player.health\", at_least = -1 }", "below the edit minimum 0"),
        ("{ field = \"player.*\", to = 250 }", "above the edit maximum 200"),
        ("{ field = \"player.health\", to = 1.5 }", "needs an integer"),
        ("{ field = \"player.health\", to = true }", "needs an integer"),
        ("{ field = \"player.health\", to = \"most\" }", "`to` is a number, true, false or \"max\""),
        ("{ field = \"player.health\" }", "either `to` or `at_least`"),
        ("{ field = \"player.health\", to = 1, at_least = 1 }", "either `to` or `at_least`"),
    ]
    {
        let message = refusal(&preset(set));
        assert!(message.contains(reason), "{set}: {message}");
    }
}

#[test]
fn a_preset_needs_a_name_of_its_own_and_words_for_the_player()
{
    let good = preset("{ field = \"player.health\", to = 1 }");
    for (presets, reason) in [
        (format!("{good}{good}"), "the id is used twice"),
        (good.replace("\"one\"", "\"One more\""), "small letters"),
        (good.replace("\"Sets it.\"", "\"\""), "`description` needs one line"),
        (good.replace("\"One\"", "\" \""), "`name` needs one line"),
        (preset(""), "names no field"),
        (good.replace("set =", "when = { field = \"none\", equals = 1 }\nset ="), "unknown field `none`"),
    ]
    {
        let message = refusal(&presets);
        assert!(message.contains(reason), "{message}");
    }
}
