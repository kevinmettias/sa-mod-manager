use super::*;
use crate::test_support::test_fixture_root;

fn opened(name: &str, bytes: &[u8]) -> (BytesPanelState, PathBuf)
{
    let path = test_fixture_root(name).join("some.bin");
    std::fs::write(&path, bytes).expect("the file");
    let mut panel = BytesPanelState::default();
    panel.open(&path).expect("opened");
    return (panel, path);
}

fn content(panel: &BytesPanelState) -> Vec<u8>
{
    let document = &panel.open.as_ref().expect("a file").file.document;
    return document.bytes_up_to(0, 1000);
}

#[test]
fn two_digits_make_a_byte_and_the_first_is_seen_at_once()
{
    let (mut panel, _) = opened("bytes-typing", &[0x11, 0x22, 0x33]);
    panel.go_to(1, 1);
    panel.type_digit(0xA).expect("typed");
    assert_eq!((content(&panel), panel.cursor), (vec![0x11, 0xA2, 0x33], 1));
    panel.type_digit(0xB).expect("typed");
    assert_eq!((content(&panel), panel.cursor), (vec![0x11, 0xAB, 0x33], 2));
    panel.undo();
    panel.undo();
    assert_eq!(content(&panel), [0x11, 0x22, 0x33]);
}

#[test]
fn bytes_are_put_in_between_and_taken_out_only_when_that_is_switched_on()
{
    let (mut panel, _) = opened("bytes-inserting", b"abc");
    panel.go_to(1, 2);
    panel.remove_marked().expect("nothing happens");
    assert_eq!(content(&panel), b"abc");
    panel.is_inserting = true;
    panel.remove_marked().expect("taken out");
    assert_eq!(content(&panel), b"a");
    panel.step(5, false);
    assert_eq!(panel.cursor, 1, "right behind the last byte");
    panel.type_byte(b'z').expect("typed");
    assert_eq!(content(&panel), b"az");
}

#[test]
fn what_is_found_is_gone_through_and_round_at_the_end()
{
    let (mut panel, _) = opened("bytes-finding", b"ab__AB__ab");
    panel.search = "ab".to_string();
    panel.search_kind = "text".to_string();
    panel.find().expect("found");
    assert_eq!((panel.found.len(), panel.cursor, panel.marked()), (3, 4, 4..6));
    panel.go_to_found(true);
    panel.go_to_found(true);
    assert_eq!(panel.cursor, 0);
    panel.go_to_found(false);
    assert_eq!(panel.cursor, 8);
    panel.search_kind = "i33".to_string();
    assert!(panel.find().is_err());
}

#[test]
fn a_place_is_asked_for_in_hex_or_from_here()
{
    let (mut panel, _) = opened("bytes-going", &[0; 64]);
    for (asked, cursor) in [("10", 0x10), ("+8", 0x18), ("-0x10", 8), ("0n32", 32)]
    {
        panel.goto = asked.to_string();
        panel.go_where_asked().expect("a place");
        assert_eq!(panel.cursor, cursor, "{asked}");
    }
    panel.goto = "40".to_string();
    assert!(panel.go_where_asked().is_err(), "behind the end");
}

#[test]
fn an_edit_is_written_and_taken_back_on_the_disk()
{
    let (mut panel, path) = opened("bytes-writing", b"before");
    panel.put(b"AFT").expect("put");
    assert!(panel.has_unwritten());
    panel.write().expect("written");
    assert!(!panel.has_unwritten());
    assert_eq!(std::fs::read(&path).expect("the file"), b"AFTore");
    panel.take_back().expect("taken back");
    assert_eq!((std::fs::read(&path).expect("the file"), content(&panel)), (b"before".to_vec(), b"before".to_vec()));
}

#[test]
fn another_file_is_compared_with_this_one()
{
    let (mut panel, path) = opened("bytes-comparing", b"one two");
    let other = path.with_file_name("other.bin");
    std::fs::write(&other, b"one TWO").expect("the other file");
    panel.compare_with(&other).expect("compared");
    let compared = panel.open.as_ref().and_then(|open| return open.compared.as_ref()).expect("beside it");
    assert_eq!(compared.differences.len(), 1);
    assert_eq!(compared.differences.first().map(|difference| return difference.first.clone()), Some(4..7));
}

#[test]
fn a_text_table_is_used_for_the_search_and_stays_with_the_next_file()
{
    let (mut panel, path) = opened("bytes-table", &[0, 0x80, 0x81, 0x80, 0x33]);
    let table = path.with_file_name("game.tbl");
    std::fs::write(&table, "80=A\n81=B\n").expect("a table");
    panel.use_table(&table).expect("read");
    panel.search = "BA".to_string();
    panel.search_kind = "text".to_string();
    panel.find().expect("found");
    assert_eq!((panel.found.len(), panel.marked()), (1, 2..4));
    panel.open(&path).expect("opened again");
    assert_eq!(panel.table.as_ref().map(|(name, _)| return name.as_str()), Some("game.tbl"));
    std::fs::write(&table, "nothing").expect("a wrong table");
    assert!(panel.use_table(&table).expect_err("refused").to_string().contains("line 1"));
    assert!(panel.table.is_some(), "the one before stays");
}

#[test]
fn the_files_inside_are_listed_and_the_marked_one_is_taken_out()
{
    let sound = |size: u32| {
        let mut sound = [&b"RIFF"[..], &size.to_le_bytes(), b"WEBP"].concat();
        sound.resize(usize::try_from(size).expect("small") + 8, 7);
        return sound;
    };
    let whole = [&b"in front"[..], &sound(40), b"between", &sound(60)].concat();
    let (mut panel, path) = opened("bytes-inside", &whole);
    let context = eframe::egui::Context::default();
    let wait = |panel: &mut BytesPanelState, is_done: &dyn Fn(&BytesPanelState) -> bool| {
        for _ in 0..500
        {
            panel.follow_inner_files(&context).expect("followed");
            if is_done(panel)
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("it takes too long");
    };
    wait(&mut panel, &|panel| return panel.inner.found.is_some());
    let places: Vec<(u64, u64)> = panel.inner.wanted().iter().map(|file| return (file.at, file.length)).collect();
    assert_eq!(places, [(8, 48), (63, 68)]);
    panel.inner.search = "dds".to_string();
    assert!(panel.inner.wanted().is_empty());
    assert_eq!(panel.marked_inner_file(), None);
    panel.go_to(63, 68);
    let chosen = panel.marked_inner_file().expect("the second one").clone();
    let folder = path.with_file_name("out");
    panel.take_out_inner(&context, vec![chosen], folder.clone()).expect("begun");
    wait(&mut panel, &|panel| return panel.inner.said.is_some());
    assert!(panel.inner.said.as_ref().is_some_and(|said| return said.starts_with("1 of 1 files")));
    assert_eq!(std::fs::read(folder.join("some-0000003F.webp")).expect("the file"), sound(60));
}

#[test]
fn a_chosen_picture_is_shown_and_a_broken_one_says_why()
{
    let mut texture = [&b"DDS "[..], &[0; 124], &[3, 2, 1, 0, 30, 20, 10, 0]].concat();
    for (at, number) in [(4, 124u32), (12, 1), (16, 2), (28, 1), (76, 32), (80, 0x40), (88, 32), (92, 0xFF_0000)]
    {
        texture.splice(at..at + 4, number.to_le_bytes());
    }
    // It has the parts of a picture, and nothing in them.
    let broken = [&b"\x89PNG\r\n\x1A\n\0\0\0\x0DIHDR\0\0\0\x02\0\0\0\x02\x08\x02\0\0\0\0\0\0\0"[..], b"\0\0\0\0IEND\0\0\0\0"].concat();
    let whole = [&b"in front"[..], &texture, &broken].concat();
    let (mut panel, _) = opened("bytes-preview", &whole);
    let context = eframe::egui::Context::default();
    let wait = |panel: &mut BytesPanelState, is_done: &dyn Fn(&mut BytesPanelState) -> bool| {
        for _ in 0..500
        {
            panel.follow_inner_files(&context).expect("followed");
            if is_done(panel)
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("it takes too long");
    };
    wait(&mut panel, &|panel| return panel.inner.found.is_some());
    assert!(panel.preview(&context).expect("nothing chosen").is_none());
    let length = |bytes: &[u8]| return u64::try_from(bytes.len()).expect("small");
    panel.go_to(8, length(&texture));
    wait(&mut panel, &|panel| return panel.preview(&context).expect("looked at").is_some());
    let Some(Preview::Picture(shown)) = panel.preview(&context).expect("looked at") else { panic!("a picture") };
    assert_eq!(shown.size(), [2, 1]);
    panel.go_to(8 + length(&texture), length(&broken));
    wait(&mut panel, &|panel| return panel.preview(&context).expect("looked at").is_some());
    assert!(matches!(panel.preview(&context), Ok(Some(Preview::None(why))) if why.contains("decode")));
}

#[test]
fn what_another_file_has_is_taken_over_and_back()
{
    let (mut panel, path) = opened("bytes-taking", b"money 100, health 50");
    let other = path.with_file_name("other.bin");
    std::fs::write(&other, b"money 999, health 77").expect("the other file");
    panel.compare_with(&other).expect("compared");
    let differences = |panel: &BytesPanelState| return panel.open.as_ref().and_then(|open| return open.compared.as_ref()).map(|compared| return compared.differences.clone()).expect("compared");
    let first = differences(&panel).first().cloned().expect("a difference");
    assert_eq!(panel.both_sides(&first), Some(("31 30 30".to_string(), "39 39 39".to_string())));
    panel.go_to(6, 3);
    assert_eq!(panel.take_over(true).expect("taken"), 1);
    assert_eq!((content(&panel), differences(&panel).len()), (b"money 999, health 50".to_vec(), 1));
    assert_eq!(panel.take_over(false).expect("taken"), 1);
    assert_eq!((content(&panel), differences(&panel).len()), (b"money 999, health 77".to_vec(), 0));
    panel.undo();
    panel.follow_comparison().expect("compared again");
    assert_eq!(differences(&panel).len(), 1, "the list follows what is taken back");
    // Longer files are compared by what was put in between.
    std::fs::write(&other, b"0123456789abcdef-more-money 999, health 50").expect("the other file");
    panel.compare_with(&other).expect("compared");
    panel.finds_moves = true;
    panel.compare_again().expect("compared");
    assert_eq!(differences(&panel).first().map(|difference| return difference.first.clone()), Some(0..0));
}

#[test]
fn the_checksum_of_a_file_is_found_and_kept_right()
{
    use crate::byte_editing::checksum_rule::ChecksumRule;
    let rule = ChecksumRule::parse("crc32 0x8..end at 0x4").expect("a rule");
    let mut bytes: Vec<u8> = (0..300_u32).map(|index| return u8::try_from(index * index % 251).expect("small")).collect();
    let value = rule.compute(&bytes).expect("computed");
    bytes.splice(4..8, value);
    let (mut panel, path) = opened("bytes-checksum", &bytes);
    panel.look_for_checksum(&eframe::egui::Context::default()).expect("begun");
    for _ in 0..2000
    {
        panel.follow_checksum().expect("followed");
        if panel.checksum.found.is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(panel.checksum.found, Some(vec![rule]));
    panel.keep_checksum(Some(rule)).expect("it fits");
    panel.go_to(100, 1);
    panel.type_byte(0x77).expect("typed");
    let told = panel.write().expect("written").expect("something was");
    assert!(told.contains("checksum"), "{told}");
    let written = std::fs::read(&path).expect("read");
    assert!(written.get(100) == Some(&0x77) && rule.fits(&written));
}

#[test]
fn a_value_is_followed_through_the_open_save_and_another()
{
    let save = |money: i32| {
        let mut save = vec![9; 300];
        save.splice(64..68, money.to_le_bytes());
        return save;
    };
    let (mut panel, path) = opened("bytes-following", &save(48_594));
    let other = path.with_file_name("other.bin");
    std::fs::write(&other, save(1200)).expect("the other save");
    assert!(panel.following.why_not().contains("another save"));
    panel.following.here = "48594".to_string();
    panel.following.others.push((other, String::new()));
    assert!(panel.following.why_not().contains("in each file"));
    panel.following.others.iter_mut().for_each(|(_, wish)| *wish = " 1200 ".to_string());
    assert_eq!(panel.following.why_not(), "");
    panel.follow_value(&eframe::egui::Context::default()).expect("begun");
    for _ in 0..2000
    {
        panel.follow_following().expect("followed");
        if panel.following.found.is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let found = panel.following.found.as_ref().expect("an answer");
    assert_eq!(found.iter().map(|one| return (one.at, one.values.clone())).collect::<Vec<_>>(), [(64, vec!["48594".to_string(), "1200".to_string()])]);
}

#[test]
fn what_is_packed_in_a_file_is_opened_changed_and_goes_back()
{
    use crate::byte_editing::checksum_rule::ChecksumRule;
    let rule = ChecksumRule::parse("sum32 0x4..end at 0x0").expect("a rule");
    // Packed without any gain, as a part is that begins with 01 after its two marks.
    let content = b"money = 500; hour = 12; a save of a made-up game".as_slice();
    let length = u16::try_from(content.len()).expect("small");
    let (low, high) = content.iter().fold((1_u32, 0_u32), |(low, high), byte| {
        let low = low.saturating_add(u32::from(*byte)) % 65_521;
        return (low, high.saturating_add(low) % 65_521);
    });
    let packed = [&[0x78, 0x01, 1], length.to_le_bytes().as_slice(), &(!length).to_le_bytes(), content, &(high << 16 | low).to_be_bytes()].concat();
    let mut whole = [&[0; 4], b"HEAD".as_slice(), &packed].concat();
    let sum = rule.compute(&whole).expect("computed");
    whole.splice(0..4, sum);
    let (mut panel, path) = opened("bytes-packed", &whole);
    panel.keep_checksum(Some(rule)).expect("it fits");
    let context = eframe::egui::Context::default();
    for _ in 0..2000
    {
        panel.follow_inner_files(&context).expect("followed");
        if panel.inner.found.is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panel.go_to(8, u64::try_from(packed.len()).expect("small"));
    panel.open_packed().expect("opened");
    assert_eq!(self::content(&panel), content);
    panel.go_to(8, 1);
    panel.type_byte(b'9').expect("typed");
    assert!(panel.back_to_whole().expect_err("not written").to_string().contains("first"));
    let told = panel.write().expect("written").expect("something was");
    assert!(told.contains("packed again into") && told.contains("the checksum fits"), "{told}");
    panel.back_to_whole().expect("back");
    let open = panel.open.as_ref().expect("the whole file");
    assert_eq!((open.file.path(), open.file.checksum_rule(), panel.cursor), (path.as_path(), Some(&rule), 8));
    // And what is packed there now is what was typed.
    let written = std::fs::read(&path).expect("read");
    let search = crate::byte_editing::inner_files::InnerSearch { range: 0..u64::MAX, goes_inside: false, limit: 5 };
    let found = crate::byte_editing::inner_files::inner_files(&written, &search, &|_| return true);
    let mut taken = Vec::new();
    crate::byte_editing::inner_files::take_out(&written, found.first().expect("still packed"), true, &mut taken).expect("unpacked");
    assert!(taken.starts_with(b"money = 900; hour"));
}

#[test]
fn a_save_is_opened_without_its_key_and_the_key_goes_over_it_again()
{
    let plain: Vec<u8> = (0..3000_u32).flat_map(|number| return if number % 3 == 0 { [0; 4] } else { (number.wrapping_mul(7) % 900).to_le_bytes() }).collect();
    let key = [0x13_u8, 0x37, 0xC0, 0xDE, 0x55];
    let hide = |bytes: &[u8]| return bytes.iter().zip(key.iter().cycle()).map(|(byte, key)| return byte ^ key).collect::<Vec<u8>>();
    let (mut panel, path) = opened("bytes-key", &hide(&plain));
    let context = eframe::egui::Context::default();
    for _ in 0..4000
    {
        panel.follow_survey(&context).expect("followed");
        if panel.survey.found.is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(panel.survey.found.as_ref().and_then(|survey| return survey.key.as_ref()).map(|key| return key.key.clone()), Some(key.to_vec()));
    panel.open_without_key().expect("opened");
    assert_eq!(Some(content(&panel).as_slice()), plain.get(..1000));
    panel.go_to(8, 1);
    panel.type_byte(0x77).expect("typed");
    let told = panel.write().expect("written").expect("something was");
    assert!(told.contains("with its key over it"), "{told}");
    let mut expected = plain;
    expected.splice(8..9, [0x77]);
    assert!(std::fs::read(&path).expect("read") == hide(&expected));
}

#[test]
fn the_list_around_the_cursor_becomes_a_table()
{
    let mut save = vec![0xEE_u8; 200];
    for index in 1..13_u8
    {
        save.extend([index, 0, 0, 0, 0x40, index.wrapping_mul(9), 1, 0, 200_u8.wrapping_sub(index), 3, 0, 0, 0, 0, 0, 0]);
    }
    save.extend([0xDD; 200]);
    let (mut panel, _) = opened("bytes-rows", &save);
    let context = eframe::egui::Context::default();
    let wait = |panel: &mut BytesPanelState| {
        for _ in 0..4000
        {
            panel.follow_rows().expect("followed");
            if !panel.rows.is_busy()
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("it takes too long");
    };
    panel.find_rows(&context, 280, None).expect("begun");
    wait(&mut panel);
    let list = panel.rows.found.as_ref().and_then(|found| return found.list.clone()).expect("a list");
    assert_eq!((list.from, list.length, list.count), (200, 16, 12));
    assert!(panel.rows.columns().iter().all(|column| return !column.is_same));
    panel.rows.shows_same = true;
    assert_eq!(panel.rows.columns().iter().map(|column| return column.length).sum::<usize>(), 16);
    panel.move_rows(16);
    panel.stretch_rows(-2);
    let moved = panel.rows.found.as_ref().and_then(|found| return found.list.clone()).expect("still there");
    assert_eq!((moved.from, moved.count), (216, 10));
    // What is typed is seen in the table at once.
    panel.go_to(216, 1);
    panel.type_byte(77).expect("typed");
    let first = moved.columns.first().copied().expect("a column");
    assert_eq!(panel.open.as_ref().map(|open| return moved.cell(&open.file.document, 0, &first)), Some("77".to_string()));
}

#[test]
fn the_values_of_a_table_are_changed_one_by_one_in_all_records_and_in_a_spreadsheet()
{
    let mut save = vec![0xEE_u8; 200];
    for index in 1..11_u8
    {
        save.extend([index, 0, 0, 0, 0x40, index.wrapping_mul(9), 1, 0, 200_u8.wrapping_sub(index), 3, 0, 0, 7, 0, 0, 0]);
    }
    // Two empty places at its end.
    save.extend([0; 32]);
    save.extend([0xDD; 200]);
    let (mut panel, path) = opened("bytes-rows-changed", &save);
    let document = |panel: &BytesPanelState| return panel.open.as_ref().map(|open| return open.file.document.bytes_up_to(0, 1000)).unwrap_or_default();
    let list = panel.open.as_ref().map(|open| return crate::byte_editing::records::Records::given(&open.file.document, 200, 16, Some(12))).expect("a list");
    panel.rows.found = Some(super::rows::FoundRows { at: 200, list: Some(list.clone()), lengths: vec![16], known: None });
    let column = list.columns.iter().find(|column| return column.offset == 8).copied().expect("a column");
    // The cursor in the third record.
    panel.go_to(200 + 2 * 16 + 9, 1);
    assert_eq!(panel.chosen_cell(), Some((2, column)));
    panel.write_cell("5000").expect("written");
    assert_eq!(document(&panel).get(240..244), Some(5000_i32.to_le_bytes().as_slice()));
    panel.write_column().expect("written");
    assert_eq!(panel.rows.said, "9 other records changed; 2 are empty and were left alone");
    let now = document(&panel);
    assert!((0..10).all(|row| return now.get(208 + row * 16..212 + row * 16) == Some(5000_i32.to_le_bytes().as_slice())));
    assert_eq!(now.get(360..392), Some([0; 32].as_slice()));
    // One step back takes all of them back.
    panel.undo();
    assert_eq!(document(&panel).get(208..210), Some([199, 3].as_slice()));
    let table = path.with_file_name("table.csv");
    panel.save_spreadsheet(&table).expect("written out");
    let text = std::fs::read_to_string(&table).expect("the table");
    std::fs::write(&table, text.replace(",5000", ",77")).expect("changed");
    panel.take_spreadsheet(&table).expect("taken over");
    assert_eq!((document(&panel).get(240), panel.rows.said.as_str()), (Some(&77), "1 value changed. Write puts that into the file"));
    panel.take_spreadsheet(&table).expect("taken over");
    assert_eq!(panel.rows.said, "Nothing in it is different");
    assert!(panel.write_cell("many").is_err());
    panel.go_to(241, 1);
    panel.read_column_as("u16").expect("it fits");
    assert_eq!(panel.chosen_cell().map(|(row, column)| return (row, column.offset, column.length)), Some((2, 8, 2)));
    panel.go_to(10, 1);
    assert_eq!(panel.chosen_cell(), None);
}

#[test]
fn a_list_that_was_described_is_there_when_the_file_is_opened_again()
{
    let mut save = vec![0xEE_u8; 20];
    for index in 1..6_u8
    {
        save.extend([index, 0, 100, 0]);
    }
    let (mut panel, path) = opened("bytes-described", &save);
    let list = panel.open.as_ref().map(|open| return crate::byte_editing::records::Records::given(&open.file.document, 20, 4, Some(5))).expect("a list");
    panel.rows.found = Some(super::rows::FoundRows { at: 20, list: Some(list), lengths: vec![4], known: None });
    panel.go_to(20, 1);
    panel.read_column_as("u16").expect("it fits");
    panel.name_column("model");
    panel.go_to(22, 1);
    panel.name_column("health");
    assert!(panel.keep_list().is_err(), "it has no name yet");
    panel.rows.name = "cars".to_string();
    panel.keep_list().expect("kept");
    // Another name for a column, kept once more under the same name.
    panel.name_column("strength");
    panel.keep_list().expect("kept");
    panel.open(&path).expect("opened again");
    let names = |panel: &BytesPanelState| return panel.open.iter().flat_map(|open| return &open.lists).map(|list| return list.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&panel), ["cars"]);
    panel.find_rows(&eframe::egui::Context::default(), 30, None).expect("found");
    let found = panel.rows.found.as_ref().expect("found");
    let list = found.list.as_ref().expect("a list");
    assert_eq!((found.known.as_deref(), panel.rows.name.as_str(), list.count), (Some("cars"), "cars", 5));
    assert_eq!(list.names, [(0, "model".to_string()), (2, "strength".to_string())]);
    // Written out, it is a template that finds them.
    let template = path.with_file_name("cars.hexpat");
    panel.write_notes_out(&template, "hexpat").expect("written");
    assert!(std::fs::read_to_string(&template).expect("the template").contains("[5] @ 0x14 [[name(\"cars\")]]"));
    panel.forget_note("cars").expect("forgotten");
    assert_eq!(names(&panel), [] as [&str; 0]);
}

#[test]
fn a_list_that_has_names_is_shown_without_a_search()
{
    let (mut panel, _) = opened("bytes-known-list", &[0, 0, 5, 1, 6, 2, 7, 3, 0]);
    let places: Vec<_> = (0..3_u64).map(|index| {
        let kind = crate::byte_editing::values::ValueKind::parse("u8").expect("known");
        return crate::byte_editing::records::NamedPlace { name: format!("cars[{index}].model"), at: 2 + index * 2, length: 1, kind };
    }).collect();
    panel.open.as_mut().expect("a file").lists = crate::byte_editing::records::known_lists(&places);
    panel.find_rows(&eframe::egui::Context::default(), 5, None).expect("found");
    assert!(!panel.rows.is_busy(), "nothing has to be searched");
    let list = panel.rows.found.as_ref().and_then(|found| return found.list.clone()).expect("a list");
    assert_eq!((list.from, list.length, list.count, list.names.clone()), (2, 2, 3, vec![(0, "model".to_string())]));
    panel.go_to(4, 1);
    panel.write_cell("60").expect("written");
    assert_eq!(content(&panel), [0, 0, 5, 1, 60, 2, 7, 3, 0]);
}

#[test]
fn a_field_of_a_template_is_typed_over_and_the_template_reads_the_file_again()
{
    let (mut panel, path) = opened("bytes-field", &[2, 0, 100, 0, 1, 0, 0, 0]);
    let template = path.with_file_name("made.hexpat");
    std::fs::write(&template, "enum Gang : u8 { Grove = 1, Ballas = 5 };\nstruct Man { u16 health; };\nstruct All { u16 count; Man men[count]; };\nAll all @ 0;\nGang gang @ 7;").expect("the template");
    let context = eframe::egui::Context::default();
    let wait = |panel: &mut BytesPanelState| {
        for _ in 0..4000
        {
            panel.follow_templates(&context).expect("followed");
            if !panel.templates.is_busy()
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("it takes too long");
    };
    let choose = |panel: &mut BytesPanelState, name: &str| {
        let run = panel.templates.run.as_mut().expect("it ran");
        run.chosen = run.rows.iter().position(|row| return row.field.name == name);
        assert!(run.chosen.is_some(), "{name}");
    };
    let values = |panel: &BytesPanelState| return panel.templates.run.iter().flat_map(|run| return &run.rows).filter(|row| return !row.value.is_empty()).map(|row| return row.value.clone()).collect::<Vec<_>>();
    panel.run_template(&context, &template).expect("begun");
    wait(&mut panel);
    assert_eq!(values(&panel), ["2", "100", "1", "0"]);
    choose(&mut panel, "gang");
    panel.write_field(&context, "Ballas").expect("written");
    wait(&mut panel);
    assert_eq!(values(&panel), ["2", "100", "1", "Ballas (5)"]);
    // Another number of men makes other fields of the same bytes.
    choose(&mut panel, "count");
    panel.write_field(&context, "1").expect("written");
    wait(&mut panel);
    assert_eq!(values(&panel), ["1", "100", "Ballas (5)"]);
    // After bytes were put in, the places are other ones.
    choose(&mut panel, "gang");
    panel.go_to(0, 1);
    panel.is_inserting = true;
    panel.type_byte(9).expect("typed");
    assert!(panel.write_field(&context, "Grove").is_err());
}

#[test]
fn followed_saves_are_told_by_the_names_of_a_template()
{
    let save = |clock: u8, men: &[u8], money: u8| return [vec![clock, u8::try_from(men.len()).expect("few")], men.to_vec(), vec![money]].concat();
    let (mut panel, path) = opened("bytes-names", &save(1, &[100], 50));
    let template = path.with_file_name("made.hexpat");
    std::fs::write(&template, "struct Man { u8 health; };\nstruct All { u8 clock; u8 count; Man men[count]; u8 money; };\nAll all @ 0;").expect("the template");
    let context = eframe::egui::Context::default();
    panel.follow_saves(true).expect("followed");
    panel.compare_by_names(&template);
    let next = |panel: &mut BytesPanelState, bytes: Vec<u8>| {
        std::fs::write(&path, bytes).expect("the save");
        let begun = std::time::Instant::now();
        while !panel.look_for_save(&context).expect("looked")
        {
            assert!(begun.elapsed() < std::time::Duration::from_secs(30), "no save was noticed");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let names = |panel: &mut BytesPanelState| {
        let begun = std::time::Instant::now();
        while panel.named.found.is_none() || panel.named.is_busy()
        {
            panel.follow_names(&context).expect("compared");
            assert!(begun.elapsed() < std::time::Duration::from_secs(30), "it takes too long");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let found = panel.named.found.as_ref().expect("found");
        assert_eq!(found.count, found.listed.len());
        return found.listed.iter().map(|one| return one.name.clone()).collect::<Vec<_>>();
    };
    next(&mut panel, save(2, &[100], 50));
    assert_eq!(names(&mut panel), ["all.clock"], "it goes on by names with the next save");
    panel.ignore_differences().expect("left out");
    assert_eq!(names(&mut panel), [] as [&str; 0]);
    // Someone has come, so the money stands elsewhere, and it is not what changed.
    next(&mut panel, save(3, &[100, 80], 50));
    assert_eq!(names(&mut panel), ["all.count", "all.men[1]"]);
    panel.ignore_nothing().expect("shown");
    assert_eq!(names(&mut panel), ["all.clock", "all.count", "all.men[1]"]);
    // A change here is seen as well.
    panel.go_to(4, 1);
    panel.type_byte(7).expect("typed");
    panel.follow_names(&context).expect("compared");
    assert_eq!(names(&mut panel), ["all.clock", "all.count", "all.men[1]", "all.money"]);
}

#[test]
fn the_saves_of_a_game_are_followed_and_what_changes_anyway_is_left_out()
{
    let save = |clock: u8, money: u8| {
        let mut save = vec![9_u8; 200];
        save.splice(20..21, [clock]);
        save.splice(100..101, [money]);
        return save;
    };
    let (mut panel, path) = opened("bytes-saves", &save(1, 50));
    let context = eframe::egui::Context::default();
    panel.follow_saves(true).expect("followed");
    let wait = |panel: &mut BytesPanelState| {
        for _ in 0..600
        {
            if panel.look_for_save(&context).expect("looked")
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("no save was noticed");
    };
    let places = |panel: &BytesPanelState| {
        let compared = panel.open.as_ref().and_then(|open| return open.compared.as_ref());
        return compared.map(|compared| return compared.differences.iter().map(|difference| return difference.first.start).collect::<Vec<_>>()).unwrap_or_default();
    };
    // The game saves over the same file, and only its clock went on.
    std::fs::write(&path, save(2, 50)).expect("the save");
    wait(&mut panel);
    assert_eq!((places(&panel), panel.side), (vec![20], BytesSide::Compared));
    assert!(panel.is_beside_the_save_before());
    panel.ignore_differences().expect("left out");
    assert_eq!(places(&panel), [] as [u64; 0]);
    // Then something was bought, and the game writes a new file.
    let next = path.with_file_name("next.bin");
    std::fs::write(&next, save(3, 40)).expect("the save");
    wait(&mut panel);
    assert_eq!((places(&panel), panel.open.as_ref().map(|open| return open.file.path().to_path_buf())), (vec![100], Some(next)));
    panel.ignore_nothing().expect("shown");
    assert_eq!(places(&panel), [20, 100]);
    panel.compare_with(&path).expect("compared");
    assert!(!panel.is_beside_the_save_before(), "this file was chosen");
    // What the manager writes itself is no save of the game.
    panel.go_to(100, 1);
    panel.type_byte(99).expect("typed");
    panel.write().expect("written");
    for _ in 0..3
    {
        std::thread::sleep(std::time::Duration::from_millis(950));
        assert!(!panel.look_for_save(&context).expect("looked"));
    }
}
