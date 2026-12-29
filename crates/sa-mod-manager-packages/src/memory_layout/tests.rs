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
