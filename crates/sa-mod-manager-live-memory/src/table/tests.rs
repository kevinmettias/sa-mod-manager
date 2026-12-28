use super::*;
use crate::made_up::MadeUp;
use sa_mod_manager_machine_code::Width;

const HEAP: u64 = 0x100_0000;

fn row(id: &str, at: &str, kind: &str) -> Entry
{
    return Entry { id: id.to_string(), name: id.to_string(), at: Some(at.to_string()), kind: Some(kind.to_string()), ..Entry::default() };
}

fn text(entry: &Entry, game: &MadeUp) -> Option<String>
{
    return entry.read(game, &Names::new()).text;
}

#[test]
fn a_row_reads_and_writes_its_value()
{
    let game = MadeUp::game(Width::Bits32);
    game.put(0x40_0100, &0x100_0200_u32.to_le_bytes());
    let health = row("health", "[main+100]+40", "f32");
    let before = health.write(&game, &Names::new(), "150.5").expect("written");
    assert_eq!(before, [0; 4]);
    assert_eq!(text(&health, &game).as_deref(), Some("150.5"));
    assert_eq!(game.bytes(0x100_0240, 4), Some(150.5_f32.to_le_bytes().to_vec()));
    let name = Entry { length: Some(8), ..row("name", "1000000", "text") };
    name.write(&game, &Names::new(), "Sweet J").expect("written");
    name.write(&game, &Names::new(), "CJ").expect("written");
    assert_eq!(text(&name, &game).as_deref(), Some("CJ"));
    assert_eq!(game.bytes(HEAP, 8).as_deref(), Some(b"CJ\0\0\0\0\0\0".as_slice()));
    assert!(name.write(&game, &Names::new(), "Big Smoke").expect_err("too long").contains("there are 8"));
    let nowhere = row("nowhere", "[main+200]+4", "i32");
    assert_eq!(nowhere.read(&game, &Names::new()), Reading { at: None, text: None, choice: None });
    assert!(nowhere.write(&game, &Names::new(), "1").is_err());
}

#[test]
fn a_row_keeps_to_its_limits_its_bits_and_its_choices()
{
    let game = MadeUp::game(Width::Bits32);
    let stars = Entry { min: Some(0.0), max: Some(6.0), ..row("stars", "1000000", "u32") };
    assert!(stars.write(&game, &Names::new(), "7").expect_err("too many").contains("0 to 6"));
    stars.write(&game, &Names::new(), "6").expect("written");
    let flag = Entry { bits: Some([4, 2]), ..row("flag", "1000000", "u32") };
    flag.write(&game, &Names::new(), "3").expect("written");
    assert_eq!(text(&flag, &game).as_deref(), Some("3"));
    assert_eq!(text(&stars, &game).as_deref(), Some("54"), "the other bits stay");
    assert!(flag.write(&game, &Names::new(), "4").expect_err("too large").contains("2 bits"));
    let weather = Entry {
        hex: true,
        choices: vec![Choice { value: "0x8".to_string(), name: "Rainy".to_string() }],
        ..row("weather", "1000010", "u16")
    };
    weather.write(&game, &Names::new(), "rainy").expect("written");
    let reading = weather.read(&game, &Names::new());
    assert_eq!((reading.text.as_deref(), reading.choice.as_deref()), (Some("0x0008"), Some("Rainy")));
}

#[test]
fn a_held_value_comes_back_and_may_move_one_way()
{
    let game = MadeUp::game(Width::Bits32);
    let table = Table { entries: vec![row("ammo", "1000000", "i32"), row("money", "1000004", "i32")] };
    let mut holding = Holding::default();
    holding.hold("ammo", Hold::Still, "30");
    holding.hold("money", Hold::MayRise, "500");
    assert_eq!(holding.keep(&table, &game, &Names::new()), []);
    let both = || return [text(&table.entries[0], &game), text(&table.entries[1], &game)].map(Option::unwrap_or_default);
    assert_eq!(both(), ["30", "500"]);
    game.put(HEAP, &29_i32.to_le_bytes());
    game.put(HEAP + 4, &700_i32.to_le_bytes());
    holding.keep(&table, &game, &Names::new());
    assert_eq!(both(), ["30", "700"]);
    game.put(HEAP + 4, &100_i32.to_le_bytes());
    holding.keep(&table, &game, &Names::new());
    assert_eq!(both(), ["30", "700"]);
    holding.release("ammo");
    game.put(HEAP, &1_i32.to_le_bytes());
    holding.keep(&table, &game, &Names::new());
    assert_eq!(both(), ["1", "700"]);
}

#[test]
fn a_row_that_says_nothing_useful_is_refused()
{
    assert!(row("a", "main+zz", "i32").check().is_err());
    assert!(row("a", "main+10", "i33").check().is_err());
    assert!(Entry { min: Some(1.0), ..row("a", "main+10", "text") }.check().is_err());
    assert!(Entry { script: Some(String::new()), ..row("a", "main+10", "i32") }.check().is_err());
    assert!(Entry { choices: vec![Choice { value: "x".to_string(), name: String::new() }], ..row("a", "main+10", "u8") }.check().is_err());
    assert_eq!(row("a", "main+10", "i32").check(), Ok(()));
}

/// What the common memory tool writes, with everything of it that is used here.
const FOREIGN: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<CheatTable CheatEngineTableVersion="42">
  <CheatEntries>
    <CheatEntry>
      <ID>0</ID>
      <Description>"Player"</Description>
      <GroupHeader>1</GroupHeader>
      <CheatEntries>
        <CheatEntry>
          <ID>1</ID>
          <Description>"Health &amp; more"</Description>
          <ShowAsSigned>0</ShowAsSigned>
          <VariableType>Float</VariableType>
          <Address>"game.exe"+0077CD98</Address>
          <Offsets>
            <Offset>540</Offset>
            <Offset>-8</Offset>
          </Offsets>
        </CheatEntry>
        <CheatEntry>
          <ID>2</ID>
          <Description>"Weather"</Description>
          <DropDownList>0:Sunny
A:Foggy</DropDownList>
          <ShowAsHex>1</ShowAsHex>
          <VariableType>2 Bytes</VariableType>
          <Address>00C81320</Address>
        </CheatEntry>
      </CheatEntries>
    </CheatEntry>
    <CheatEntry>
      <ID>3</ID>
      <Description>"No wanted level"</Description>
      <VariableType>Auto Assembler Script</VariableType>
      <AssemblerScript>[ENABLE]
game.exe+1000:
  db 90 90
[DISABLE]
</AssemblerScript>
    </CheatEntry>
    <CheatEntry>
      <ID>4</ID>
      <Description>"Name"</Description>
      <VariableType>String</VariableType>
      <Length>12</Length>
      <Unicode>1</Unicode>
      <ZeroTerminate>1</ZeroTerminate>
      <Address>other.dll+10</Address>
    </CheatEntry>
    <CheatEntry>
      <ID>5</ID>
      <Description>"Strange"</Description>
      <VariableType>Custom</VariableType>
      <Address>1000</Address>
    </CheatEntry>
  </CheatEntries>
  <UserdefinedSymbols>
    <SymbolEntry>
      <Name>money</Name>
      <Address>00B7CE50</Address>
    </SymbolEntry>
  </UserdefinedSymbols>
  <LuaScript>print("hello")</LuaScript>
</CheatTable>
"#;

#[test]
fn a_table_of_the_common_tool_is_read()
{
    let imported = from_exchange(FOREIGN, "GAME.exe").expect("a table");
    let [health, weather, script, name] = imported.table.entries.as_slice() else { panic!("four rows: {:#?}", imported.table) };
    assert_eq!((health.id.as_str(), health.name.as_str(), health.group.as_str()), ("health_more", "Health & more", "Player"));
    assert_eq!((health.at.as_deref(), health.kind.as_deref()), (Some("[[main+0x77CD98]-0x8]+0x540"), Some("f32")));
    assert_eq!((weather.at.as_deref(), weather.kind.as_deref(), weather.hex), (Some("0xC81320"), Some("u16"), true));
    assert_eq!(weather.choices[1], Choice { value: "0xA".to_string(), name: "Foggy".to_string() });
    assert!(script.script.as_deref().is_some_and(|script| return script.contains("db 90 90")));
    assert_eq!((name.kind.as_deref(), name.length), (Some("utf16"), Some(24)));
    assert_eq!(imported.names, Names::from([("money".to_string(), 0xB7_CE50)]));
    assert_eq!(imported.notes.len(), 2, "{:?}", imported.notes);
}

#[test]
fn a_table_comes_back_from_the_file_of_the_common_tool()
{
    let imported = from_exchange(FOREIGN, "game.exe").expect("a table");
    let mut table = imported.table;
    table.entries.push(Entry { bits: Some([3, 1]), ..row("flag", "main+0x20", "u32") });
    table.entries.push(Entry { length: Some(6), ..row("bytes", "main+0x30", "hex") });
    table.entries.push(row("deep", "[game.dll+0x4]", "i64"));
    let written = to_exchange(&table, "game.exe").expect("written");
    assert!(written.contains("<Address>game.exe+77CD98</Address>"), "{written}");
    let again = from_exchange(&written, "game.exe").expect("a table");
    assert_eq!(again.table, table);
    assert_eq!(again.notes, [] as [String; 0]);
}

#[test]
fn what_is_no_table_is_refused()
{
    for text in ["", "no xml", "<a><b></a>", "<Other/>", "<CheatTable>", "</CheatTable>"]
    {
        assert!(from_exchange(text, "game.exe").is_err(), "{text}");
    }
}
