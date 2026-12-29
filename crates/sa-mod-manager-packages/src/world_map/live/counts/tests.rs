use super::*;
use crate::save_layout::parse_save_layout;

/// A program that was built for 0x400000 and lies there.
struct Memory
{
    parts: Vec<(u64, Vec<u32>)>,
}

impl ProgramMemory for Memory
{
    fn base(&self) -> u64
    {
        return 0x40_0000;
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        let part = self.parts.iter().find_map(|(from, numbers)| {
            let bytes: Vec<u8> = numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
            let from = usize::try_from(at.checked_sub(*from)?).ok()?;
            return bytes.get(from..from.checked_add(into.len())?).map(<[u8]>::to_vec);
        });
        if let Some(part) = &part
        {
            into.copy_from_slice(part);
        }
        return part.is_some();
    }
}

const SAVE: &str = r#"
[[format]]
id = "demo"
match = { name_glob = "*.demo" }
endian = "little"

[[format.field]]
path = "found"
at = 0
type = "u32"

[[format.array]]
path = "discs"
at = 4
count = 4
stride = 4
element = { type = "u32" }

[[format.array]]
path = "tags"
at = 0x14
count = 5
stride = 8
element = { fields = [
    { path = "name", at = 0, type = "u32" },
    { path = "done", at = 4, type = "bits", bit_offset = 0, bit_count = 1 },
] }

[[format.array]]
path = "jumps"
at = 0x3C
count = 3
stride = 8
element = { fields = [
    { path = "name", at = 0, type = "u32" },
    { path = "closed", at = 4, type = "bits", bit_offset = 0, bit_count = 1 },
    { path = "level", at = 4, type = "bits", bit_offset = 1, bit_count = 2 },
] }

[[format.array]]
path = "shops"
at = 0x56
count = 1
stride = 2
element = { fields = [
    { path = "bakery", at = 0, type = "bits", bit_offset = 0, bit_count = 1 },
    { path = "garage", at = 0, type = "bits", bit_offset = 7, bit_count = 1 },
    { path = "casino", at = 1, type = "bits", bit_offset = 1, bit_count = 1 },
] }

[[format.array]]
path = "hits"
at = 0x54
count = 2
stride = 1
element = { type = "u8" }
"#;

const LISTS: &str = r#"
[[number]]
fills = "found"
at = [0x401000, 0x10]

[[list]]
fills = "discs"
at = [0x401000, 0x20]
count = { at = [0x401000, 0x10] }
stride = 4
value = [{ at = [0] }]

[[list]]
fills = "tags"
key = "name"
at = [0x402000]
count = 5
stride = 0x8
value = [{ field = "name", at = [0] }, { field = "done", at = [4], is = 2 }]

[[list]]
fills = "jumps"
key = "name"
at = [0x403000, 0]
next = 0x8
value = [
    { field = "name", at = [0xC, 0] },
    { field = "closed", at = [0], type = "u8", bit = 3 },
    { field = "level", at = [0], bit = 4, bits = 2 },
]

[[list]]
fills = "shops"
packed = true
at = [0x405000]
count = 10
stride = 0x4
value = [{ at = [0], bit = 0 }]

[[list]]
fills = "hits"
at = [0x404000]
count = 2
stride = 0x8
value = [{ at = [0, 0x4], type = "u8", each = { stride = 0x10, count = { at = [0, 0] } } }]
"#;

#[derive(Debug, Deserialize)]
struct Lists
{
    #[serde(default)]
    list: Vec<ListSchema>,
    #[serde(default)]
    number: Vec<NumberSchema>,
}

fn parse(text: &str) -> Result<Counted, String>
{
    let lists: Lists = toml::from_str(text).expect("the tables are valid");
    return Counted::parse(&lists.list, &lists.number, 0x40_0000);
}

/// A save with two discs, three of five tags, one jump and one of the first two on the list.
fn save() -> AnnotatedLayout
{
    let numbers: [u32; 21] = [2, 71, 72, 0, 0, 11, 1, 12, 1, 13, 1, 14, 0, 15, 0, 21, 2, 22, 1, 23, 0];
    let mut bytes: Vec<u8> = numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
    bytes.extend([0b01, 0, 0b1, 0]);
    let layout = parse_save_layout(SAVE).expect("the layout is valid");
    let format = layout.match_file("one.demo", 88).expect("the format matches");
    return format.interpret(&bytes).expect("the save is read");
}

/// The game after that: a third disc, the fourth tag, the second jump at level 3 and a
/// second one on the list. Its lists stand in another order than those of the save.
fn game() -> Memory
{
    let mut player = vec![0; 12];
    player.splice(4..5, [3]);
    player.splice(8..12, [71, 72, 73, 0]);
    let hit = |count: u32, done: [u32; 2]| return vec![count, done[0], 0, 0, 0, done[1]];
    return Memory {
        parts: vec![
            (0x40_1000, vec![0x50_0000]),
            (0x50_0000, player),
            (0x40_2000, vec![15, 0, 14, 2, 13, 2, 12, 2, 11, 2]),
            (0x40_3000, vec![0x60_0000]),
            // Its flags, a number, the next one and where its name stands.
            (0x60_0000, vec![0x08, 0, 0x60_0100, 0x61_0000]),
            (0x60_0100, vec![0x30, 0, 0x60_0200, 0x61_0010]),
            (0x60_0200, vec![0x10, 0, 0x60_0000, 0x61_0020]),
            (0x61_0000, vec![23]),
            (0x61_0010, vec![22]),
            (0x61_0020, vec![21]),
            (0x40_4000, vec![0x62_0000, 0, 0x62_0100, 0]),
            (0x62_0000, hit(2, [1, 1])),
            (0x62_0100, hit(1, [0, 1])),
            // The bakery, a shop that no field of the save is for, and the casino.
            (0x40_5000, vec![1, 0, 1, 0, 0, 0, 0, 0, 0, 1]),
        ],
    };
}

fn value(save: &AnnotatedLayout, path: &str) -> u64
{
    let field = save.fields.iter().find(|field| return field.path == path).unwrap_or_else(|| panic!("no field {path}"));
    return field.value.as_u64().expect("a number");
}

#[test]
fn what_the_running_game_has_done_since_is_in_the_save_as_it_would_be()
{
    let counted = parse(LISTS).expect("the lists are valid");
    let counts = counted.read(&game()).expect("all of it can be read");
    let mut now = save();
    assert!(counts.put_into(&mut now));
    let values = |paths: &[&str]| return paths.iter().map(|path| return value(&now, path)).collect::<Vec<u64>>();
    assert_eq!(values(&["found", "discs[0]", "discs[2]", "discs[3]"]), [3, 71, 73, 0]);
    let tags: Vec<u64> = (0..5).map(|tag| return value(&now, &format!("tags[{tag}].done"))).collect();
    assert_eq!(tags, [1, 1, 1, 1, 0], "each by its own name");
    assert_eq!(values(&["jumps[0].level", "jumps[1].level", "jumps[1].closed", "jumps[2].closed"]), [1, 3, 0, 1]);
    assert_eq!(values(&["hits[0]", "hits[1]"]), [0b11, 0], "a list has as many as the game says");
    assert_eq!(values(&["shops[0].bakery", "shops[0].garage", "shops[0].casino"]), [1, 0, 1], "each by the number of its bit");
    assert!(!counts.put_into(&mut now), "nothing more is new");
    let raw = now.fields.iter().find(|field| return field.path == "jumps[1].level").map(|field| return field.raw_bytes.clone());
    assert_eq!(raw, Some(vec![0b111]), "the other bits of the byte stay in it");
}

#[test]
fn a_game_that_has_loaded_nothing_yet_takes_nothing_away()
{
    let counted = parse(LISTS).expect("the lists are valid");
    let mut memory = game();
    memory.parts.iter_mut().filter(|(at, _)| return *at == 0x40_2000).for_each(|(_, tags)| *tags = vec![11, 0, 12, 0, 13, 0, 14, 0, 15, 0]);
    let mut now = save();
    let counts = counted.read(&memory).expect("it can be read");
    assert!(!counts.put_into(&mut now), "the save has three tags");
    assert_eq!(value(&now, "discs[2]"), 0, "and no other list is taken either");

    memory.parts.retain(|(at, _)| return *at != 0x62_0100);
    assert_eq!(counted.read(&memory), None, "a part of it cannot be read");
    assert_eq!(Counted::default().read(&memory), None, "the package names none");
}

#[test]
fn a_mistake_names_its_list()
{
    let refused = |from: &str, to: &str| return parse(&LISTS.replacen(from, to, 1)).expect_err("it is refused");
    let either = refused("next = 0x8", "stride = 0x8\nnext = 0x8");
    assert!(either.contains("`jumps`") && either.contains("`stride`"), "{either}");
    assert!(refused("count = 5\n", "").contains("`tags`"), "nothing says how long it is");
    assert!(refused("key = \"name\"", "key = \"title\"").contains("`title`"));
    assert!(refused("bit = 4, bits = 2", "bit = 31, bits = 2").contains("32 bits"));
    assert!(refused("is = 2", "is = 2, bit = 1").contains("either"));
    assert!(refused("value = [{ at = [0], bit = 0 }]", "value = [{ field = \"casino\", at = [0], bit = 0 }]").contains("packed"));
}

#[test]
fn of_a_long_list_only_what_a_checklist_names_is_read()
{
    let mut counted = parse(LISTS).expect("the lists are valid");
    let names = ["discs", "hits[1]", "tags[3]"].into_iter().collect();
    counted.read_only(&names);
    let mut memory = game();
    // Nobody asks for the first list of targets, so it need not be there.
    memory.parts.retain(|(at, _)| return *at != 0x62_0000);
    let counts = counted.read(&memory).expect("what is asked for can be read");
    let mut now = save();
    assert!(counts.put_into(&mut now));
    assert_eq!([value(&now, "hits[0]"), value(&now, "hits[1]")], [0b01, 0], "the first one stays as it was saved");
    assert_eq!([value(&now, "discs[2]"), value(&now, "found")], [73, 2], "a list that is searched is read whole, and nobody named the total");
    assert_eq!(value(&now, "tags[3].done"), 1, "a list with names of its own is read whole too");
}
