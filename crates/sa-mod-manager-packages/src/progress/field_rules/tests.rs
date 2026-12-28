use super::*;
use crate::parse_save_layout;

const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { size = 16 }
endian = "little"

[[format.field]]
path = "game.id"
at = 0
type = "u8"

[[format.field]]
path = "game.bridges_open"
at = 1
type = "u8"

[[format.array]]
path = "players"
at = 4
count = 2
stride = 4
element = { fields = [ { path = "health", at = 0, type = "u8" }, { path = "max_health", at = 1, type = "u8" } ] }
"#;

fn save(bytes: [u8; 6]) -> AnnotatedLayout
{
    let [game, bridges, one, one_at_most, two, two_at_most] = bytes;
    let save = [game, bridges, 0, 0, one, one_at_most, 0, 0, two, two_at_most, 0, 0, 0, 0, 0, 0];
    let layout = parse_save_layout(LAYOUT).expect("parse the layout");
    let format = layout.match_file("demo", 16).expect("the format fits");
    return format.interpret(&save).expect("read the save");
}

fn rule(text: &str) -> FieldRule
{
    return toml::from_str::<FieldRuleSchema>(text).expect("parse the rule").resolve(&[]).expect("the rule fits");
}

fn broken(rule: &FieldRule, then: [u8; 6], now: [u8; 6]) -> Vec<(String, Option<String>, String)>
{
    let (then, now) = (save(then), save(now));
    let fields = FieldsThenAndNow::new(&then, &now);
    let found = rule.broken((&then, &fields), |_| return vec!["“The bridge”".to_string()]);
    return found.into_iter().map(|broken| return (broken.field, broken.other, broken.what)).collect();
}

const HEALTH: &str = r#"
field = "players[*].health"
at_most_field = "players[*].max_health"
level = "risky"
reason = "the game cuts it off"
"#;

#[test]
fn a_field_is_held_against_the_one_beside_it_in_its_own_record()
{
    let rule = rule(HEALTH);
    assert_eq!(broken(&rule, [0, 0, 90, 100, 50, 60], [0, 0, 100, 100, 60, 60]), Vec::new());
    let found = broken(&rule, [0, 0, 90, 100, 50, 60], [0, 0, 90, 100, 61, 60]);
    let expected = ("players[1].health".to_string(), Some("players[1].max_health".to_string()), "61 is above 60".to_string());
    assert_eq!(found, vec![expected.clone()]);
    // Lowering the limit breaks it as well.
    let lowered = broken(&rule, [0, 0, 90, 100, 61, 61], [0, 0, 90, 100, 61, 60]);
    assert_eq!(lowered, vec![expected]);
}

#[test]
fn what_was_wrong_before_is_not_told_of_a_change()
{
    assert_eq!(broken(&rule(HEALTH), [0, 0, 120, 100, 50, 60], [0, 0, 110, 100, 50, 60]), Vec::new());
}

#[test]
fn a_change_waits_for_what_has_to_be_done_before_it_and_only_in_its_own_game()
{
    let mut rule = rule("field = \"game.bridges_open\"\nlevel = \"stops\"\nreason = \"the story opens them\"\nwhen = { field = \"game.id\", equals = 1 }");
    assert_eq!(broken(&rule, [1, 0, 0, 0, 0, 0], [1, 1, 0, 0, 0, 0]).len(), 1, "any change is told");
    assert_eq!(broken(&rule, [1, 1, 0, 0, 0, 0], [1, 1, 5, 9, 0, 0]), Vec::new(), "it did not change");
    assert_eq!(broken(&rule, [2, 0, 0, 0, 0, 0], [2, 1, 0, 0, 0, 0]), Vec::new(), "this is the save of another game");
    rule.kind = RuleKind::After(vec!["story/bridge".to_string()]);
    let found = broken(&rule, [1, 0, 0, 0, 0, 0], [1, 1, 0, 0, 0, 0]);
    assert_eq!(found, vec![("game.bridges_open".to_string(), None, "“The bridge” is not done yet".to_string())]);
}

#[test]
fn a_rule_that_cannot_be_is_refused()
{
    for (text, why) in [
        ("field = \"a\"\nlevel = \"note\"\nreason = \" \"", "needs a `field` and a `reason`"),
        ("field = \"a\"\nat_least_field = \"b\"\nat_most_field = \"c\"\nlevel = \"note\"\nreason = \"r\"", "only one of"),
        ("field = \"a\"\nat_least_field = \"b[*]\"\nlevel = \"note\"\nreason = \"r\"", "has no `*`"),
        ("field = \"a\"\nafter = [\"story/none\"]\nlevel = \"note\"\nreason = \"r\"", "`story/none`"),
    ]
    {
        let refused = toml::from_str::<FieldRuleSchema>(text).expect("parse the rule").resolve(&[]).expect_err("this rule cannot be");
        assert!(refused.contains(why), "{refused}");
    }
}
