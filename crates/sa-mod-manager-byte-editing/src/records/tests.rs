use super::*;

/// The vehicles of a made-up garage: a number, a name, where it stands, its colours and how much it can take.
fn garage(count: u32) -> Vec<u8>
{
    let names = ["infernus", "sultan", "bmx", "turismo", "pcj600", "hydra", "cheetah"];
    return (0..count).flat_map(|index| {
        let mut record = (400 + index * 13 % 211).to_le_bytes().to_vec();
        let mut name = names[usize::try_from(index).expect("small") % names.len()].as_bytes().to_vec();
        name.resize(16, 0);
        record.extend(name);
        for place in [2495.3 + index as f32 * 7.5, -1687.2 - index as f32, 13.5]
        {
            record.extend(place.to_le_bytes());
        }
        record.extend([0xF0 - u8::try_from(index % 9).expect("small"), 0x72, 0xAA, 0x89]);
        record.extend(1000_i32.to_le_bytes());
        record.extend([0; 8]);
        return record;
    }).collect();
}

const LENGTH: usize = 4 + 16 + 12 + 4 + 4 + 8;

fn noise(length: usize, seed: u64) -> Vec<u8>
{
    let mut number = seed;
    return (0..length).map(|_| {
        number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        return number.to_le_bytes()[6];
    }).collect();
}

fn save(count: u32) -> Vec<u8>
{
    return [noise(700, 3), count.to_le_bytes().to_vec(), garage(count), noise(900, 5)].concat();
}

#[test]
fn a_list_is_found_from_any_place_in_it()
{
    let save = save(20);
    for at in [704, 704 + 5, 704 + 9 * 48 + 30, 704 + 19 * 48 + 2]
    {
        let found = Records::around(&save, at, None).expect("a list");
        assert_eq!((found.from, found.length, found.count, found.has_count), (704, LENGTH, 20, true), "from {at}");
    }
    assert_eq!(Records::around(&save, 100, None), None, "noise before it");
    assert_eq!(Records::around(&save, 704 + 20 * 48 + 500, None), None, "noise behind it");
    assert_eq!(Records::around(&vec![0; 9000], 4000, None), None, "empty room");
    assert_eq!(Records::around(&Vec::new(), 0, None), None);
}

#[test]
fn the_columns_say_what_they_hold()
{
    let save = save(20);
    let found = Records::around(&save, 800, None).expect("a list");
    let told: Vec<(usize, usize, String, bool)> = found.columns.iter().map(|column| return (column.offset, column.length, column.kind.id(), column.is_same)).collect();
    let text = |offset: usize, length: usize, kind: &str, is_same: bool| return (offset, length, kind.to_string(), is_same);
    assert_eq!(told, [
        text(0, 4, "i32", false), text(4, 12, "text", false), text(16, 4, "i32", true), text(20, 4, "f32", false), text(24, 4, "f32", false), text(28, 4, "f32", true),
        text(32, 4, "hex", false), text(36, 4, "i32", true), text(40, 4, "i32", true), text(44, 4, "i32", true),
    ]);
    let row: Vec<String> = found.columns.iter().take(6).map(|column| return found.cell(&save, 3, column)).collect();
    assert_eq!(row, ["439", "turismo", "0", "2517.8", "-1690.2", "13.5"]);
    assert_eq!(found.place(3, &found.columns[1]), 704 + 3 * 48 + 4);
}

/// As San Andreas keeps the zones of its map: corners as short numbers, and a name. Nothing says how many there are, and
/// the bytes before the list are like those in it, so only what makes sense tells where a record begins.
#[test]
fn a_list_that_was_cut_a_byte_too_early_is_put_right()
{
    let zones = ["SUNMA", "SUNNN", "BATTP", "PARA", "CIVI", "BAYV", "CITYS", "OCEAF", "SILLY", "WESTP", "JUNIHI", "DOH"];
    let mut list: Vec<u8> = Vec::new();
    for (index, name) in zones.iter().enumerate()
    {
        let step = i16::try_from(index).expect("small") * 137;
        for corner in [-3000 + step, -2990 + step * 2, 1200 - step, 777 + step]
        {
            list.extend(corner.to_le_bytes());
        }
        let mut name = name.as_bytes().to_vec();
        name.resize(12, 0);
        list.extend(name);
    }
    let save = [noise(501, 3), vec![0; 3], list, noise(400, 9)].concat();
    let found = Records::around(&save, 600, None).expect("a list");
    assert_eq!((found.length, found.from % 4), (20, 504 % 4), "{found:?}");
    // The row of a zone can begin with its corners or with its name, which nothing in the bytes tells.
    let of_kind = |kind: &str| return found.columns.iter().filter(|column| return column.kind.id() == kind).count();
    assert_eq!((of_kind("i16"), of_kind("text"), of_kind("hex")), (4, 1, 0), "{found:?}");
    let all: Vec<String> = (0..found.count).flat_map(|row| return found.columns.iter().map(move |column| return (row, column))).map(|(row, column)| return found.cell(&save, row, column)).collect();
    for expected in ["-2589", "-2168", "789", "1188", "PARA", "JUNIHI"]
    {
        assert!(all.iter().any(|cell| return cell == expected), "{expected} in {all:?}");
    }
}

#[test]
fn a_list_can_be_given_by_hand()
{
    let save = save(20);
    let given = Records::given(&save, 704, 48, None);
    assert_eq!((given.count, given.has_count, given.columns.len()), (20, true, 10));
    let part = Records::given(&save, 704 + 48, 48, Some(5));
    assert_eq!((part.count, part.has_count), (5, false));
    assert_eq!(Records::given(&save, 704, 48, Some(9999)).count, (save.len() as u64 - 704) / 48, "no more than there are");
    assert_eq!(Records::given(&save, 5000, 48, None).count, 0);
}

#[test]
fn a_column_is_read_as_another_kind()
{
    let bytes: Vec<u8> = (0..5_u8).flat_map(|row| return [row, 0, 7, 0, 1, 2, 3, 4, 0, 0, 128, 63]).collect();
    let mut list = Records::given(&bytes, 0, 12, Some(5));
    list.columns = [(0, 4), (4, 1), (5, 3), (8, 4)].map(|(offset, length)| return Column { offset, length, kind: ValueKind::Bytes, is_same: false }).to_vec();
    let kind = |name: &str| return ValueKind::parse(name).expect("known");
    let first = list.columns[0];
    list.read_as(&bytes, &first, kind("u16")).expect("it fits");
    let second = list.columns[2];
    list.read_as(&bytes, &second, kind("u16")).expect("it fits");
    let last = *list.columns.last().expect("a column");
    list.read_as(&bytes, &last, kind("f32")).expect("it fits");
    let told: Vec<_> = list.columns.iter().map(|column| return (column.offset, column.kind.id(), column.is_same, list.cell(&bytes, 3, column))).collect();
    let told: Vec<_> = told.iter().map(|(offset, kind, is_same, cell)| return (*offset, kind.as_str(), *is_same, cell.as_str())).collect();
    // One that is longer than the column takes in the next, and of what is left over each half is one.
    assert_eq!(told, [(0, "u16", false, "3"), (2, "u16", true, "7"), (4, "u16", true, "513"), (6, "u16", true, "1027"), (8, "f32", true, "1")]);
    assert!(list.read_as(&bytes, &last, kind("f64")).is_err());
    assert!(list.read_as(&bytes, &Column { offset: 1, ..last }, kind("u8")).is_err());
}

#[test]
fn a_list_is_found_in_a_piece_of_something_larger()
{
    let bytes = save(20);
    let copied = crate::source::Copied { at: 0x100_0000, bytes };
    let found = Records::around(&copied, 0x100_0000 + 704 + 9 * 48 + 30, None).expect("a list");
    assert_eq!((found.from, found.length, found.count), (0x100_0000 + 704, LENGTH, 20));
    assert!(Records::around(&copied, 0xFF_0000, None).is_none(), "nothing is known there");
}

#[test]
fn a_column_is_given_a_name_and_loses_it_again()
{
    let bytes = vec![1_u8; 40];
    let mut list = Records::given(&bytes, 0, 8, Some(5));
    let last = *list.columns.last().expect("a column");
    let first = list.columns[0];
    list.set_name(&last, " health ");
    list.set_name(&first, "number");
    assert_eq!((list.name(&last), list.column("NUMBER")), (Some("health"), Some(&first)));
    list.set_name(&first, "id");
    assert_eq!(list.names.iter().map(|(_, name)| return name.as_str()).collect::<Vec<_>>(), ["id", "health"]);
    list.set_name(&last, "");
    assert_eq!(list.name(&last), None);
}
