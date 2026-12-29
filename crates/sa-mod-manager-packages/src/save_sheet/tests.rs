use super::*;

const SHEET: &str = r#"
[[names]]
id = "weather"
values = [[0, "Sunny"], [8, "Rain"]]

[[names]]
id = "pistols"
values = [[0, "Nothing"], [22, "Pistol"]]

[[group]]
name = "Player"

[[group.value]]
name = "Money"
also_called = ["cash"]
unit = "$"
field = "player.money"
also = ["player.shown_money"]

[[group.value]]
name = "Weather"
field = "header.weather"
names = "weather"

[[group]]
name = "Weapons"
columns = ["Weapon", "Ammo"]

[[group.value]]
name = "Pistols"
fields = ["weapon.2.type", "weapon.2.ammo"]
names = ["pistols", ""]

[[group.value]]
name = "Fists"
fields = ["weapon.0.type", ""]
"#;

#[test]
fn a_sheet_names_fields_and_their_values()
{
    let sheet = parse_save_sheet(SHEET).expect("the sheet");
    let names: BTreeMap<&str, String> = sheet.field_names().collect();
    assert_eq!(names.get("weapon.2.ammo").map(String::as_str), Some("Weapons: Pistols, Ammo"));
    assert_eq!(names.get("player.money").map(String::as_str), Some("Player: Money"));
    assert_eq!(names.get("player.shown_money"), None, "it goes with another field");
    let called = ["player.money", "player.shown_money", "weapon.2.ammo", "weather"].map(|address| return sheet.called(address));
    assert_eq!(called, [Some("Money".to_string()), Some("Money".to_string()), Some("Pistols (Ammo)".to_string()), None]);
    assert_eq!(sheet.called("weapon[2].ammo").as_deref(), Some("Pistols (Ammo)"), "a save can write the place in a list the other way");
    let weather = sheet.groups.first().and_then(|group| return group.values.get(1)).and_then(|value| return value.present().next());
    let names = weather.and_then(|field| return field.names.clone()).expect("names of the weather");
    assert_eq!((names.name_of("8"), names.name_of("9")), (Some("Rain"), None));
}

#[test]
fn a_record_is_called_by_what_it_holds_and_found_by_that_name()
{
    let text = SHEET.replace("name = \"Pistols\"", "name = \"Weapon 1\"\ncalled_by = { field = \"weapon.2.type\", names = \"pistols\" }");
    let sheet = parse_save_sheet(&text).expect("the sheet");
    let holding = |number: &'static str| return move |address: &str| return (address == "weapon.2.type").then_some(number);
    let weapon = sheet.groups.last().and_then(|group| return group.values.first()).expect("the weapon");
    assert_eq!((weapon.title(holding("22")), weapon.title(holding("99"))), ("Pistol", "Weapon 1"));
    let names = |sheet: &SaveSheet| -> Vec<String> {
        return sheet.groups.iter().flat_map(|group| return &group.values).map(|value| return value.name.clone()).collect();
    };
    assert_eq!(names(&sheet.matching("pist", holding("22"))), ["Weapon 1"]);
    assert_eq!(names(&sheet.matching(" weapons ", holding("22"))), ["Weapon 1", "Fists"], "the name of a group stands for all of it");
    assert_eq!(names(&sheet.matching("Cash", holding("22"))), ["Money"], "it has another name as well");
    assert_eq!(names(&sheet.matching("pist weapons", holding("22"))), ["Weapon 1"], "one word in the name, one in that of the group");
    assert_eq!(names(&sheet.matching("weapon's pistol", holding("22"))), ["Weapon 1"], "with a sign that the names do not have");
    assert_eq!(sheet.matching("nothing of it", holding("22")), SaveSheet::default());
    let of_save = |number: &'static str| {
        let sheet = sheet.clone().of_save(|address| return Some(if address == "weapon.2.type" { number } else { "1" }.to_string()));
        let address = weapon.present().next().map(|field| return field.address.clone()).expect("its field");
        return sheet.called(&address);
    };
    assert_eq!([of_save("22"), of_save("99")].map(Option::unwrap_or_default), ["Pistol (Weapon)", "Weapon 1 (Weapon)"], "a sentence names it like the page");
}

#[test]
fn a_number_that_is_yes_or_no_is_told_in_these_words()
{
    let sheet = parse_save_sheet("[[group]]\nname = \"G\"\n[[group.value]]\nname = \"V\"\nfield = \"a\"\nnames = \"yes-no\"\n").expect("the sheet");
    let field = sheet.groups.first().and_then(|group| return group.values.first()?.present().next()).expect("the field");
    let told = ["1", "true", "0", "false"].map(|value| return field.called(value).unwrap_or_default());
    assert_eq!(told, ["Yes", "Yes", "No", "No"]);

    let plain = parse_save_sheet("[[group]]\nname = \"G\"\n[[group.value]]\nname = \"V\"\nfield = \"a\"\n").expect("the sheet");
    let told = ["1", "true", "false"].map(|value| return plain.told(|_| return Some(value)).remove(0).told);
    assert_eq!(told, ["1", "Yes", "No"], "only a number can be something else");
}

#[test]
fn a_share_of_one_is_told_and_typed_as_a_percentage()
{
    let text = "[[group]]\nname = \"G\"\n[[group.value]]\nname = \"V\"\nfield = \"a\"\nmin = 0\nmax = 2\npercent = true\n";
    let sheet = parse_save_sheet(text).expect("the sheet");
    let told = ["0.15", "0.15000000596046448", "1", "0", "0.075"].map(|value| return sheet.told(|_| return Some(value)).remove(0).told);
    assert_eq!(told, ["15%", "15%", "100%", "0%", "7.5%"]);
    assert_eq!(["15%", " 15 % ", "15", "115%"].map(share_of), [Some(0.15), Some(0.15), Some(0.15), Some(1.15)]);
    assert_eq!(share_of("much"), None);
    for wrong in ["none = -1\npercent = true", "names = \"yes-no\"\npercent = true"]
    {
        let error = parse_save_sheet(&text.replace("percent = true", wrong)).expect_err(wrong).to_string();
        assert!(error.contains("is a `percent`"), "{error}");
    }
}

#[test]
fn the_number_that_stands_for_nothing_is_told_as_none()
{
    let text = "[[group]]\nname = \"G\"\n[[group.value]]\nname = \"V\"\nfield = \"a\"\nmin = 0\nmax = 20\nnone = -1\n";
    let sheet = parse_save_sheet(text).expect("the sheet");
    let told = ["-1", "0", "20"].map(|value| return sheet.told(|_| return Some(value)).remove(0).told);
    assert_eq!(told, ["None", "0", "20"]);
    let sheet = parse_save_sheet(text).expect("the sheet");
    assert_eq!(["-1", "0"].map(|value| return sheet.is_none_at("a", value)), [true, false]);
    assert!(!sheet.is_none_at("b", "-1"), "nothing is said of it");
    for (wrong, why) in [("none = 5", "between"), ("none = 20", "between")]
    {
        let error = parse_save_sheet(&text.replace("none = -1", wrong)).expect_err(wrong).to_string();
        assert!(error.contains(why), "{error}");
    }
    let error = parse_save_sheet(&text.replace("min = 0\nmax = 20\n", "")).expect_err("no limits").to_string();
    assert!(error.contains("goes with `min` and `max`"), "{error}");
}

#[test]
fn only_what_a_save_has_is_left()
{
    let sheet = parse_save_sheet(SHEET).expect("the sheet");
    let save = ["player.money", "weapon.2.ammo"];
    let left = sheet.clone().of_save(|address| return save.contains(&address).then(String::new));
    let told: Vec<(&str, Vec<&str>)> = left
        .groups
        .iter()
        .map(|group| return (group.name.as_str(), group.values.iter().map(|value| return value.name.as_str()).collect()))
        .collect();
    assert_eq!(told, [("Player", vec!["Money"]), ("Weapons", vec!["Pistols"])]);
    let money = left.groups.first().and_then(|group| return group.values.first()).and_then(|value| return value.present().next());
    assert!(money.is_some_and(|field| return field.also.is_empty()), "the save has no second field for it");
    let pistols = left.groups.last().and_then(|group| return group.values.first()).expect("the pistols");
    assert_eq!(pistols.fields.iter().map(Option::is_some).collect::<Vec<_>>(), [false, true], "the columns stay where they are");
    assert_eq!(sheet.of_save(|_| return None), SaveSheet::default());
}

#[test]
fn a_place_in_a_list_is_found_however_the_save_writes_it()
{
    assert_eq!(["stats.int.5", "a[2].b[3]", "a.2.b.3", "money"].map(other_spelling), ["stats.int[5]", "a.2.b.3", "a[2].b[3]", "money"]);
    let left = parse_save_sheet(SHEET).expect("the sheet").of_save(|address| return (address == "weapon[2].ammo").then(String::new));
    let fields: Vec<&str> = left.field_names().map(|(address, _)| return address).collect();
    assert_eq!(fields, ["weapon[2].ammo"], "it has the address of this save");
}

#[test]
fn a_value_is_listed_only_while_its_conditions_hold()
{
    let text = "[[group]]\nname = \"Friends\"\n[[group.value]]\nname = \"Ann\"\nfield = \"ann\"\n\
                when = [{ field = \"met\", bit = 1 }, { field = \"ann\", at_least = 0, at_most = 100 }]\n";
    let sheet = parse_save_sheet(text).expect("the sheet");
    let is_listed = |met: &str, ann: &str| {
        let held = |address: &str| return Some(if address == "met" { met } else { ann }.to_string());
        return sheet.clone().of_save(held) != SaveSheet::default();
    };
    assert!(is_listed("2", "0") && is_listed("7", "100"));
    assert!(!is_listed("5", "12"), "nobody has met her");
    assert!(!is_listed("2", "-100") && !is_listed("2", "4294967196"), "she has left");
    assert_eq!(sheet.of_save(|address| return (address == "ann").then(|| return "12".to_string())), SaveSheet::default());
}

#[test]
fn a_value_can_wait_for_a_bit_to_go()
{
    let text = "[[group]]\nname = \"Garage\"\n[[group.value]]\nname = \"Car\"\nfield = \"car\"\nwhen = [{ field = \"flags\", no_bit = 9 }]\n";
    let sheet = parse_save_sheet(text).expect("the sheet");
    let is_listed = |flags: &str| return sheet.clone().of_save(|address| return Some(if address == "flags" { flags } else { "411" }.to_string())) != SaveSheet::default();
    assert!(is_listed("18432") && is_listed("26624"), "it is open");
    assert!(!is_listed("18944"), "the game keeps it shut");
}

#[test]
fn what_cannot_be_meant_is_refused_with_its_place()
{
    let group = |values: &str| return format!("[[group]]\nname = \"G\"\n[[group.value]]\nname = \"V\"\n{values}\n");
    let cases = [
        (group("fields = [\"a\", \"b\"]"), "has 2 field(s), and the group has 1 column(s)"),
        (group(""), "needs either `field` or `fields`"),
        (group("field = \"\""), "names no field"),
        (group("field = \"a\"\nmin = 1"), "needs both `min` and `max`"),
        (group("field = \"a\"\nmin = 2\nmax = 1"), "`min` that is not below its `max`"),
        (group("field = \"a\"\nnames = \"none\""), "asks for the names `none`"),
        (group("field = \"a\"\ncalled_by = { field = \"b\", names = \"none\" }"), "asks for the names `none`"),
        (group("field = \"a\"\nwhen = [{ field = \"b\" }]"), "has a `when` for `b` without `bit`"),
        ("[[names]]\nid = \"yes-no\"\nvalues = []\n".to_string(), "stand for a switch"),
        (group("field = \"a\"\nalso = [\"a\"]"), "has the field `a`, which another value has already"),
        (group("field = \"a\"\nsize = 1"), "unknown field `size`"),
        ("[[group]]\nname = \"G\"\n".to_string(), "the group `G` has no value"),
        ("[[names]]\nid = \"n\"\nvalues = [[1, \"A\"], [1, \"B\"]]\n".to_string(), "call the value 1 by two names"),
    ];
    for (text, reason) in cases
    {
        let error = parse_save_sheet(&text).expect_err(reason).to_string();
        assert!(error.contains(reason), "{error}\nshould say: {reason}");
    }
}

#[test]
fn two_saves_are_compared_by_what_a_value_is_and_not_by_its_place()
{
    let text = SHEET
        .replace("name = \"Pistols\"", "name = \"Weapon 1\"\ncalled_by = { field = \"weapon.2.type\", names = \"pistols\" }")
        .replace("name = \"Fists\"\nfields = [\"weapon.0.type\", \"\"]", "name = \"Weapon 2\"\ncalled_by = { field = \"weapon.3.type\", names = \"pistols\" }\nfields = [\"weapon.3.type\", \"weapon.3.ammo\"]\nnames = [\"pistols\", \"\"]");
    let sheet = parse_save_sheet(&text).expect("the sheet");
    let told = |held: &[(&str, &str)]| {
        let held: BTreeMap<&str, &str> = held.iter().copied().collect();
        return sheet.told(|address| return held.get(address).copied());
    };
    let first = [("player.money", "350.125"), ("header.weather", "0"), ("weapon.2.type", "22"), ("weapon.2.ammo", "17"), ("weapon.3.type", "24"), ("weapon.3.ammo", "7")];
    let second = [("player.money", "350.1212"), ("header.weather", "8"), ("weapon.2.type", "24"), ("weapon.2.ammo", "7"), ("weapon.3.type", "22"), ("weapon.3.ammo", "30")];
    let found = named_differences(told(&first), told(&second));
    let lines: Vec<String> = found
        .iter()
        .map(|one| {
            let word = |value: Option<&ToldValue>| return value.map_or("-", |value| return value.told.as_str()).to_string();
            return format!("{}: {} to {}", one.either().expect("a value").name, word(one.ours.as_ref()), word(one.theirs.as_ref()));
        })
        .collect();
    let expected = [
        "Weather: Sunny to Rain", "Pistol, Ammo: 17 to 30",
        "Weapon 2, Weapon: 24 to -", "Weapon 2, Ammo: 7 to -", "Weapon 1, Weapon: - to 24", "Weapon 1, Ammo: - to 7",
    ];
    assert_eq!(lines, expected, "a weapon without a name goes by its place, and the money reads the same");
    assert_eq!(found.get(1).and_then(|one| return one.theirs.as_ref()).map(|value| return value.address.as_str()), Some("weapon.3.ammo"));
    assert_eq!(told(&[("player.money", "350.0004")]).first().map(|value| return value.told.as_str()), Some("$350"));
}

#[test]
fn an_empty_place_that_only_one_save_has_is_no_difference()
{
    let text = "[[group]]\nname = \"Garage\"\n[[group.value]]\nname = \"First\"\nfield = \"first\"\n[[group.value]]\nname = \"Second\"\nfield = \"second\"\n";
    let sheet = parse_save_sheet(text).expect("the sheet");
    let told = |first: Option<&'static str>, second: Option<&'static str>| return sheet.told(|address| return if address == "first" { first } else { second });
    let names = |found: Vec<NamedDifference>| return found.iter().filter_map(|one| return Some(one.either()?.name.clone())).collect::<Vec<_>>();
    assert_eq!(names(named_differences(told(None, None), told(Some("0"), Some("411")))), ["Second"]);
    assert_eq!(names(named_differences(told(Some("false"), Some("0.0")), told(None, None))), Vec::<String>::new());
    assert_eq!(names(named_differences(told(Some("411"), None), told(Some("0"), None))), ["First"], "both have it, and one is empty now");
}

#[test]
fn what_only_one_save_has_stands_in_its_group()
{
    let sheet = parse_save_sheet(SHEET).expect("the sheet");
    let first = |address: &str| return [("weapon.2.ammo", "200.0")].into_iter().find(|(at, _)| return *at == address).map(|(_, value)| return value);
    let second = |address: &str| {
        let held = [("player.money", "5"), ("weapon.2.type", "22"), ("weapon.2.ammo", "17.5")];
        return held.into_iter().find(|(at, _)| return *at == address).map(|(_, value)| return value);
    };
    let found = named_differences(sheet.told(first), sheet.told(second));
    let lines: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|one| return (one.either().map_or("", |value| return value.name.as_str()), one.ours.as_ref().map(|value| return value.told.as_str())))
        .collect();
    assert_eq!(lines, [("Pistols, Ammo", Some("200")), ("Pistols, Weapon", None), ("Money", None)]);
}

#[test]
fn what_only_the_reader_of_a_game_knows_is_named_without_a_value()
{
    let sheet = parse_save_sheet(SHEET).expect("the sheet");
    let layout = |route: &str| {
        let text = format!("[[format]]\nid = \"demo\"\nmatch = {{ size = 4 }}\nendian = \"little\"\n{route}\n[[format.field]]\npath = \"player.money\"\nat = 0\ntype = \"u32\"\n");
        let layout = crate::parse_save_layout(&text).expect("the layout");
        return layout.match_file("demo.sav", 4).expect("the format fits").interpret(&[7, 0, 0, 0]).expect("the save reads");
    };
    let told = |route: &str| return sheet.told_in(&layout(route)).into_iter().map(|value| return (value.name, value.told)).collect::<Vec<_>>();
    assert_eq!(told("route = true"), [("Money".to_string(), "$7".to_string())]);
    let with_the_rest = told("");
    assert!(with_the_rest.contains(&("Money".to_string(), "$7".to_string())));
    assert!(with_the_rest.contains(&("Pistols, Ammo".to_string(), String::new())), "{with_the_rest:?}");
}
