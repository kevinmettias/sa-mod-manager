use super::super::{SaveLayout, parse_save_layout};
use super::*;

/// Two weapons with a name and how many there are, two shops with nothing but a
/// name, a list by position, and a script that runs.
const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { name_glob = "*.demo" }
endian = "little"

[[format.field]]
path = "weapon_count"
at = 0
type = "u8"
confidence = "verified"
edit = { min = 0, max = 9 }

[[format.field]]
path = "cash"
at = 1
type = "u8"
confidence = "verified"
edit = { min = 0, max = 200 }

[[format.array]]
path = "weapons"
at = 2
count = 2
element = { fields = [
    { path = "name", at = 0, type = "u8" },
    { path = "number", at = 1, type = "u8" },
    { path = "ammo", at = 2, type = "u8", confidence = "verified", edit = { min = 0, max = 200 } },
] }

[[format.array]]
path = "parts"
at = 8
count = 2
element = { type = "u8", confidence = "verified", edit = { min = 0, max = 200 } }

[[format.array]]
path = "shops"
at = 10
count = 2
element = { fields = [
    { path = "name", at = 0, type = "u8" },
    { path = "is_owned", at = 1, type = "bool8", confidence = "verified", edit = { min = 0, max = 1 } },
] }
"#;

const RULES: &str = r#"
[[format.transfer]]
fields = ["weapon_count"]
never = true

[[format.transfer]]
fields = ["weapons[*].*", "parts[*]"]
same = ["weapons[*].name"]
"#;

/// Count, cash, two weapons (name, number, ammo), two parts, two shops (name, owned).
const OURS: [u8; 14] = [2, 50, 7, 1, 30, 8, 1, 40, 5, 6, 3, 0, 4, 1];

fn with_rules(rules: &str) -> Result<SaveLayout, AppError>
{
    return parse_save_layout(&format!("{LAYOUT}\n{rules}"));
}

/// How the fields of a save go over, by path.
fn read(rules: &str, bytes: &[u8]) -> BTreeMap<String, Transfer>
{
    let layout = with_rules(rules).expect("the rules are accepted");
    let format = layout.match_file("a.demo", 14).expect("the format matches");
    let save = format.interpret(bytes).expect("the save is read");
    return save.fields.iter().map(|field| return field.path.clone()).zip(format.transfers(&save)).collect();
}

fn changed(index: usize, value: u8) -> Vec<u8>
{
    return OURS.iter().enumerate().map(|(at, held)| return if at == index { value } else { *held }).collect();
}

/// The paths whose value means something else in the other save.
fn told_apart(rules: &str, other: &[u8]) -> Vec<String>
{
    let theirs = read(rules, other);
    return read(rules, &OURS).into_iter().filter(|(path, ours)| return theirs.get(path) != Some(ours)).map(|(path, _)| return path).collect();
}

#[test]
fn a_record_is_told_by_what_the_package_names()
{
    assert!(told_apart(RULES, &OURS).is_empty());
    assert_eq!(read(RULES, &OURS).get("weapon_count"), Some(&Transfer::Never));
    assert_eq!(read(RULES, &OURS).get("cash"), Some(&Transfer::Free));

    assert_eq!(told_apart(RULES, &changed(2, 9)), ["parts[0]", "weapons[0].ammo", "weapons[0].name", "weapons[0].number"]);
    assert!(told_apart(RULES, &changed(3, 9)).is_empty(), "how many there are does not name the weapon");
}

#[test]
fn a_record_no_rule_is_about_has_to_be_the_same_in_all_that_is_read_only()
{
    assert_eq!(told_apart("", &changed(3, 9)), ["weapons[0].ammo", "weapons[0].name", "weapons[0].number"]);
    assert_eq!(told_apart(RULES, &changed(12, 9)), ["shops[1].is_owned", "shops[1].name"]);
    assert!(told_apart("", &changed(4, 9)).is_empty() && told_apart("", &changed(8, 9)).is_empty());
}

#[test]
fn a_rule_that_names_no_field_is_refused()
{
    for (rule, reason) in [
        ("fields = [\"weapon_cuont\"]\nnever = true", "`weapon_cuont` is no field of this format"),
        ("fields = [\"cash\"]", "either `same` or `never = true`"),
        ("fields = [\"cash\"]\nnever = true\nsame = []", "either `same` or `never = true`"),
        ("fields = []\nnever = true", "names no field"),
        ("fields = [\"weapons[*].ammo\"]\nsame = [\"weapons[*].hash\"]", "`weapons[*].hash` of `same`"),
        ("fields = [\"cash\"]\nsame = [\"weapons[*].name\"]", "`weapons[*].name` of `same`"),
    ]
    {
        let message = with_rules(&format!("[[format.transfer]]\n{rule}\n")).expect_err("the rule is refused").to_string();
        assert!(message.contains("format `demo`") && message.contains(reason), "{rule}: {message}");
    }
}
