use super::*;
use sa_mod_manager_live_memory::made_up::MadeUp;
use sa_mod_manager_live_memory::space::Width;

const LAYOUT: &str = r#"
[guard]
programs = ["Watcher.exe"]

[[version]]
name = "2.0"
base = 0x400000
known_by = { at = [0x400010], is = 7 }

[[version]]
name = "1.0"
base = 0x400000
known_by = { at = [0x400010], is = 5 }

[[version.value]]
id = "money"
name = "Money"
at = [0x400020]
type = "i32"

[[version.value]]
id = "health"
name = "Health"
group = "Player"
at = [0x400030, 0x14]
type = "f32"
max = 100

[[version.value]]
id = "name"
name = "Name"
at = "main+40"
type = "text"
length = 8

[[version.script]]
id = "endless"
name = "Endless"
text = "[ENABLE]\nmain+50:\ndb 90 90\n[DISABLE]\nmain+50:\ndb 01 02\n"
"#;

#[test]
fn the_running_version_brings_its_table()
{
    let layout = parse_memory_layout(LAYOUT).expect("the layout is right");
    let game = MadeUp::game(Width::Bits32);
    assert!(layout.version_of(&game).is_none(), "nothing stands there yet");
    game.put(0x40_0010, &5u32.to_le_bytes());
    game.put(0x40_0020, &1500i32.to_le_bytes());
    game.put(0x40_0030, &0x100_0000u32.to_le_bytes());
    game.put(0x100_0014, &72.5f32.to_le_bytes());
    game.put(0x40_0040, b"Carl\0\0\0\0");
    let version = layout.version_of(&game).expect("its mark is there");
    assert_eq!(version.name, "1.0");
    let read = |id: &str| {
        let entry = version.table.entries.iter().find(|entry| return entry.id == id).expect("in the table");
        return entry.read(&game, &Names::new()).text.expect("it can be read");
    };
    assert_eq!((read("money"), read("health"), read("name")), ("1500".to_string(), "72.5".to_string(), "Carl".to_string()));
    assert_eq!(layout.guard.programs, ["Watcher.exe"]);
}

#[test]
fn a_mistake_is_named_with_the_version_and_the_entry_it_is_in()
{
    let refused = |from: &str, to: &str| {
        assert!(LAYOUT.contains(from), "{from}");
        return parse_memory_layout(&LAYOUT.replace(from, to)).expect_err("it is wrong").to_string();
    };
    assert!(refused("at = [0x400020]", "at = [0x20]").contains("version `1.0`: `money`"));
    assert!(refused("at = [0x400020]", "at = []").contains("an address is empty"));
    assert!(refused("type = \"i32\"", "type = \"i33\"").contains("`Money`"));
    assert!(refused("id = \"name\"", "id = \"money\"").contains("`money` is there twice"));
    assert!(refused("db 90 90", "db 9Z").contains("endless"));
    assert!(refused("max = 100", "most = 100").contains("most"), "an unknown field is a mistake");
}

/// Every `memory.toml` that comes with the manager is right, and each address in it is one of the program.
#[test]
fn the_layouts_that_come_with_the_manager_are_right()
{
    let packages = crate::package_store::platform_packages().expect("the bundled packages");
    let mut found = 0;
    for record in packages.records()
    {
        let layout = memory_layout_of(&packages, &record.id).unwrap_or_else(|err| panic!("{err}"));
        found += usize::from(!layout.versions.is_empty() || !layout.guard.modules.is_empty());
        for entry in layout.versions.iter().flat_map(|version| return &version.table.entries)
        {
            entry.check().unwrap_or_else(|err| panic!("{}: {err}", record.id));
        }
    }
    assert!(found >= 2, "{found} packages have one");
}

#[test]
fn the_things_that_a_game_has_many_of_are_a_list()
{
    let list = r#"
[[version.list]]
id = "people"
name = "People"
at = [0x400100, 0x0, 0x0]
count = [0x400100, 0x8]
length = 0x20
used = { at = [0x400100, 0x4, 0x0], mask = 0x80, is = 0 }

[[version.list.column]]
id = "health"
name = "Health"
at = [0x4]
type = "f32"

[[version.list.column]]
id = "east"
name = "East"
at = [0xC, 0x30]
type = "f32"
"#;
    let layout = parse_memory_layout(&format!("{LAYOUT}{list}")).expect("the layout is right");
    let people = layout.versions.iter().flat_map(|version| return &version.lists).next().expect("a list");
    assert_eq!((people.first.as_str(), people.columns.iter().filter_map(|column| return column.at.as_deref()).collect::<Vec<_>>()), ("[[main+0x100]+0x0]+0x0", vec!["it+0x4", "[it+0xC]+0x30"]));
    // How far one is from the person is worked out from a value of the table and a column.
    let near = list.replace("length = 0x20", "length = 0x20\nnear = { to = [\"health\"], by = [\"east\"] }");
    let layout = parse_memory_layout(&format!("{LAYOUT}{near}")).expect("the layout is right");
    let near_one = layout.versions.iter().flat_map(|version| return &version.lists).next().and_then(|people| return people.near.clone()).expect("it is known");
    assert_eq!(near_one.to.iter().filter_map(|value| return value.at.as_deref()).collect::<Vec<_>>(), ["[main+0x30]+0x14"]);
    assert!(parse_memory_layout(&format!("{LAYOUT}{}", near.replace("[\"health\"]", "[\"nobody\"]"))).expect_err("refused").to_string().contains("nobody"));
    // The names of a value can be those that the save editor of the package has.
    let named = list.replace("at = [0x4]\ntype = \"f32\"", "at = [0x4]\ntype = \"u16\"\nnames = \"cars\"\nonly_shown = true");
    let names = named_values("[[names]]\nid = \"cars\"\nvalues = [[411, \"Infernus\"], [522, \"NRG-500\"]]\n[[other]]\nid = 5\n");
    let layout = parse_with_names(&format!("{LAYOUT}{named}"), &|id| return names.get(id).cloned()).expect("the layout is right");
    let people = layout.versions.iter().flat_map(|version| return &version.lists).next().expect("a list");
    let columns: Vec<_> = people.columns.iter().map(|column| return (column.choices.last().map(|choice| return choice.name.as_str()), people.is_only_shown(column))).collect();
    assert_eq!(columns, [(Some("NRG-500"), true), (None, false)]);
    assert!(parse_memory_layout(&format!("{LAYOUT}{named}")).expect_err("refused").to_string().contains("no names `cars`"));
    for wrong in [list.replace("length = 0x20", "length = 0"), list.replace("type = \"f32\"", "type = \"f33\""), list.replace("0x400100", "0x100")]
    {
        let why = parse_memory_layout(&format!("{LAYOUT}{wrong}")).expect_err("refused").to_string();
        assert!(why.contains("list `people`"), "{why}");
    }
}

#[test]
fn a_known_crash_is_found_by_its_place_in_this_version_only()
{
    let crash = "[[version.crash]]\nat = [0x401010, 0x401020]\nmeans = \"A model is damaged.\"\nadvice = \"Take it off.\"\nsource = \"a list\"\n";
    let layout = parse_memory_layout(&format!("{LAYOUT}{crash}")).expect("the layout is right");
    let [newer, older] = layout.versions.as_slice() else
    {
        panic!("there are two versions");
    };
    assert_eq!(older.crash_at(0x1020).map(|crash| return crash.means.as_str()), Some("A model is damaged."));
    assert!(older.crash_at(0x1021).is_none() && newer.crash_at(0x1020).is_none());
    assert_eq!(older.mark(), Some((0x40_0010, 5)));

    let refused = |crash: &str| return parse_memory_layout(&format!("{LAYOUT}{crash}")).err().map(|why| return why.to_string()).unwrap_or_default();
    assert!(refused(&format!("{crash}{crash}")).contains("0x401010 is there twice"));
    assert!(refused(&crash.replace("0x401010", "0x10")).contains("before the `base`"));
    assert!(refused(&crash.replace("A model is damaged.", " ")).contains("needs `at`, `means` and `advice`"));
}
