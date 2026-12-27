//! A synthetic decrypted save body in the real PSO framing, with made-up
//! content: `PSIN` data, `PMAP` block map, `PSCH` schema, `CHKS` checksum.

use super::super::{FLOAT_STAT, INT_STAT, WIDE_STAT, items};
use super::saved_results::SavedResults;
use crate::{HEADER_SIZE, TITLE_END, title_checksum};
use crate::jooat::{jooat_digest, jooat_update, member_hash, stat_hash};
use crate::pso::{
    CHECKSUM_SEED, KIND_ARRAY, KIND_FLOAT, KIND_INT, KIND_STRING, KIND_STRUCTURE, KIND_UNSIGNED,
    KIND_VECTOR,
};

const SCRIPT_BLOCK: u32 = 0xb000_0001;
const LIST: u32 = 0xb000_0002;
const LIST_ARRAY: u32 = 0xb000_0003;
const LIST_ENTRY: u32 = 0xb000_0004;
const MOSAICS: u32 = 0xb000_0005;
const MAP_VARIABLES: u32 = 0xb000_0006;
/// What of the block of squares stands before the first.
const UNCOVERED_BEFORE: usize = 3;
const ENTRY_SIZE: usize = 96;
const DOOR_SIZE: usize = 32;
/// Space before the list, so its members need the 18-bit member offset.
const SCRIPT_PADDING: usize = 0x1_2340;

/// The made-up content of one synthetic save.
pub(super) struct Fixture
{
    pub(super) done: Vec<&'static str>,
    pub(super) bridges: [i32; 3],
    pub(super) wildlife: i32,
    pub(super) mosaics: [i32; 2],
    pub(super) int_stats: Vec<(&'static str, i32)>,
    pub(super) wide_stats: Vec<(&'static str, u64)>,
    pub(super) float_stats: Vec<(&'static str, f32)>,
    pub(super) skipped_label: Option<&'static str>,
    /// `None` for a save without any result record.
    pub(super) results: Option<SavedResults>,
    /// Hour and minute, for a save that keeps the game's own variables.
    pub(super) clock: Option<[u32; 2]>,
    /// How much of each square of the map is uncovered. The pointer to them and
    /// their number stand in a block of their own.
    pub(super) uncovered: Vec<u8>,
    /// The name and the place of each door.
    pub(super) doors: Vec<(&'static str, [f32; 3])>,
}

impl Default for Fixture
{
    fn default() -> Self
    {
        return Self {
            done: Vec::new(),
            bridges: [0; 3],
            wildlife: 0,
            mosaics: [0; 2],
            int_stats: Vec::new(),
            wide_stats: vec![
                ("SP_PSTAT_BOOL0", 0),
                ("SP_PSTAT_BOOL1", 0),
                ("SP_PSTAT_BOOL2", 0),
            ],
            float_stats: Vec::new(),
            skipped_label: None,
            results: None,
            clock: None,
            uncovered: Vec::new(),
            doors: Vec::new(),
        };
    }
}

struct Structure
{
    name: u32,
    size: usize,
    members: Vec<(u32, u8, usize, u32)>,
}

struct Block
{
    name: u32,
    bytes: Vec<u8>,
}

impl Fixture
{
    /// The save: a plaintext header without a title, followed by the body.
    pub(super) fn save(&self) -> Vec<u8>
    {
        let labels = self.labels();
        let mut structures = structures(&labels);
        let mut script = self.script_block(&labels);
        if let Some(results) = &self.results
        {
            let (bytes, members, definitions) = results.members(script.len());
            script.extend_from_slice(&bytes);
            let block = structures.first_mut().expect("the script block");
            block.size = script.len();
            block.members.extend(members);
            structures.extend(definitions.into_iter().map(|(name, size, members)| {
                return Structure { name, size, members };
            }));
        }
        let mut blocks = vec![
            Block { name: SCRIPT_BLOCK, bytes: script },
            Block { name: INT_STAT, bytes: self.int_stat_block() },
            Block { name: WIDE_STAT, bytes: self.wide_stat_block() },
            Block { name: FLOAT_STAT, bytes: self.float_stat_block() },
        ];
        if let Some([hour, minute]) = self.clock
        {
            let name = member_hash("CSimpleVariablesSaveStructure");
            let bytes = [hour.to_be_bytes(), minute.to_be_bytes()].concat();
            blocks.push(Block { name, bytes });
            structures.push(Structure {
                name,
                size: 8,
                members: vec![
                    (member_hash("GameClockHour"), KIND_UNSIGNED, 0, 0),
                    (member_hash("GameClockMinute"), KIND_UNSIGNED, 4, 0),
                ],
            });
        }
        if !self.uncovered.is_empty()
        {
            let count = u16::try_from(self.uncovered.len()).expect("the made-up map is small");
            blocks.push(Block { name: 2, bytes: [&[0xEE; UNCOVERED_BEFORE], self.uncovered.as_slice()].concat() });
            let number = u32::try_from(blocks.len()).expect("a few blocks");
            let pointer = u32::try_from(UNCOVERED_BEFORE).expect("a few bytes") << 12 | number;
            let bytes = [&[0; 4], &pointer.to_be_bytes()[..], &[0x7f; 4], &count.to_be_bytes(), &count.to_be_bytes()].concat();
            blocks.push(Block { name: MAP_VARIABLES, bytes });
            structures.push(Structure { name: MAP_VARIABLES, size: 16, members: vec![(member_hash("fogOfWar"), KIND_ARRAY, 4, 31)] });
        }
        if !self.doors.is_empty()
        {
            let name = member_hash("CSaveDoors__DoorState");
            blocks.push(Block { name, bytes: self.door_block() });
            structures.push(Structure {
                name,
                size: DOOR_SIZE,
                members: vec![
                    (member_hash("postion"), KIND_VECTOR, 0, 0),
                    (member_hash("doorEnumHash"), KIND_INT, 16, 0),
                    (member_hash("doorState"), KIND_INT, 24, 0),
                ],
            });
        }
        let mut body = b"PSIN\0\0\0\0\x70\x70\x70\x70\x70\x70\x70\x70".to_vec();
        let mut entries = Vec::new();
        for block in &blocks
        {
            entries.extend_from_slice(&block.name.to_be_bytes());
            entries.extend_from_slice(&be(body.len()));
            entries.extend_from_slice(&be(0));
            entries.extend_from_slice(&be(block.bytes.len()));
            body.extend_from_slice(&block.bytes);
        }
        let data_length = body.len();
        overwrite(&mut body, 4, &be(data_length));
        push_chunk(&mut body, *b"PMAP", &{
            let mut map = be(1).to_vec();
            map.extend_from_slice(&be(blocks.len())[2..]);
            map.extend_from_slice(&[0x70, 0x70]);
            map.extend_from_slice(&entries);
            map
        });
        push_chunk(&mut body, *b"PSCH", &schema(&structures));
        push_checksum(&mut body);
        let padding = body.len().next_multiple_of(16);
        body.resize(padding, 0x70);
        let mut save = vec![0u8; HEADER_SIZE];
        let title = title_checksum(&save).expect("title checksum");
        overwrite(&mut save, TITLE_END, &title.to_be_bytes());
        save.extend_from_slice(&body);
        return save;
    }

    fn labels(&self) -> Vec<&'static str>
    {
        return items::MISSIONS
            .iter()
            .chain(&items::HOBBIES)
            .chain(&items::STRANGERS)
            .chain(&items::RANDOM_EVENTS)
            .chain(&items::MISCELLANEOUS)
            .chain(&items::FRIENDS)
            .chain(&items::OPTIONAL_STRANGERS)
            .chain(&items::OPTIONAL_ACTIVITIES)
            .chain(&items::OTHER_ACTIVITIES)
            .copied()
            .filter(|label| return Some(*label) != self.skipped_label)
            .collect();
    }

    fn script_block(&self, labels: &[&str]) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for word in self.bridges.iter().chain([&self.wildlife]).chain(&self.mosaics)
        {
            bytes.extend_from_slice(&word.to_be_bytes());
            bytes.extend_from_slice(&[0; 4]);
        }
        bytes.resize(SCRIPT_PADDING, 0);
        for label in labels
        {
            let start = bytes.len();
            bytes.resize(start + ENTRY_SIZE, 0);
            overwrite(&mut bytes, start, label.as_bytes());
            overwrite(&mut bytes, start + 32, &0.5f32.to_be_bytes());
            overwrite(&mut bytes, start + 40, &i32::from(self.done.contains(label)).to_be_bytes());
            overwrite(&mut bytes, start + 48, &group(label).to_be_bytes());
        }
        bytes.extend_from_slice(&12.5f32.to_be_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&0i32.to_be_bytes());
        bytes.extend_from_slice(&[0; 4]);
        return bytes;
    }

    fn int_stat_block(&self) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for (name, value) in &self.int_stats
        {
            bytes.extend_from_slice(&stat_hash(name).to_be_bytes());
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        return bytes;
    }

    fn float_stat_block(&self) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for (name, value) in &self.float_stats
        {
            bytes.extend_from_slice(&stat_hash(name).to_be_bytes());
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        return bytes;
    }

    fn door_block(&self) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for (name, place) in &self.doors
        {
            let start = bytes.len();
            bytes.extend(place.iter().flat_map(|coordinate| return coordinate.to_be_bytes()));
            bytes.extend_from_slice(&[0; 4]);
            bytes.extend_from_slice(&stat_hash(name).to_be_bytes());
            bytes.resize(start + DOOR_SIZE, 0);
        }
        return bytes;
    }

    fn wide_stat_block(&self) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for (name, value) in &self.wide_stats
        {
            bytes.extend_from_slice(&stat_hash(name).to_be_bytes());
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        return bytes;
    }
}

/// The group the game puts an entry in; even ones are not counted.
fn group(label: &str) -> i32
{
    let groups: [(&[&str], i32); 7] = [
        (&items::MISSIONS, 1),
        (&items::HOBBIES, 3),
        (&items::STRANGERS, 7),
        (&items::RANDOM_EVENTS, 9),
        (&items::MISCELLANEOUS, 11),
        (&items::FRIENDS, 13),
        (&items::OPTIONAL_ACTIVITIES, 12),
    ];
    let found = groups.iter().find(|(labels, _)| return labels.contains(&label));
    return found.map_or(8, |(_, group)| return *group);
}

fn structures(labels: &[&str]) -> Vec<Structure>
{
    let list_size = labels.len() * ENTRY_SIZE + 16;
    return vec![
        Structure {
            name: SCRIPT_BLOCK,
            size: SCRIPT_PADDING + list_size,
            members: vec![
                (member_hash("BRIDGES_FLOWN_UNDER_FLAGS"), KIND_INT, 0, 0),
                (member_hash("BRIDGES_FLOWN_UNDER_FLAGS_2"), KIND_INT, 8, 0),
                (member_hash("BRIDGES_FLOWN_UNDER_FLAGS_3"), KIND_INT, 16, 0),
                (member_hash("WILDLIFE_PHOTOGRAPHY_FLAGS"), KIND_INT, 24, 0),
                (member_hash("PHOTOGRAPHY_MONKEY_FLAGS"), KIND_STRUCTURE, 32, MOSAICS),
                (member_hash("COMP_PERCENT_SAVED_ARRAY"), KIND_STRUCTURE, SCRIPT_PADDING, LIST),
            ],
        },
        Structure {
            name: MOSAICS,
            size: 16,
            members: vec![
                (member_hash("PHOTOGRAPHY_MONKEY_FLAGS_1"), KIND_INT, 0, 0),
                (member_hash("PHOTOGRAPHY_MONKEY_FLAGS_2"), KIND_INT, 8, 0),
            ],
        },
        Structure {
            name: LIST,
            size: list_size,
            members: vec![
                (member_hash("struct_g_CompletionPercentage"), KIND_STRUCTURE, 0, LIST_ARRAY),
                (
                    member_hash("Game_Complete_Percentage"),
                    KIND_FLOAT,
                    labels.len() * ENTRY_SIZE,
                    0,
                ),
                (
                    member_hash("Has_100_Percent_Been_Reached"),
                    KIND_INT,
                    labels.len() * ENTRY_SIZE + 8,
                    0,
                ),
            ],
        },
        Structure {
            name: LIST_ARRAY,
            size: labels.len() * ENTRY_SIZE,
            members: labels
                .iter()
                .enumerate()
                .map(|(index, label)| {
                    let name = member_hash(&format!("{label}_Saved"));
                    return (name, KIND_STRUCTURE, index * ENTRY_SIZE, LIST_ENTRY);
                })
                .collect(),
        },
        Structure {
            name: LIST_ENTRY,
            size: ENTRY_SIZE,
            members: vec![
                (member_hash("Marked_as_Completed"), KIND_INT, 40, 0),
                (member_hash("CompPercentage_Label"), KIND_STRING, 0, 0x10_0000),
                (member_hash("CompPercentage_Weighting"), KIND_FLOAT, 32, 0),
                (member_hash("CompPercentage_Grouping"), KIND_INT, 48, 0),
                (member_hash("Runtime_defined_location_X"), KIND_FLOAT, 80, 0),
                (member_hash("Runtime_defined_location_Y"), KIND_FLOAT, 88, 0),
            ],
        },
    ];
}

fn schema(structures: &[Structure]) -> Vec<u8>
{
    let mut index = be(structures.len()).to_vec();
    let mut definitions = Vec::new();
    let first = 12 + structures.len() * 8;
    for structure in structures
    {
        index.extend_from_slice(&structure.name.to_be_bytes());
        index.extend_from_slice(&be(first + definitions.len()));
        definitions.extend_from_slice(&be(structure.members.len()));
        definitions.extend_from_slice(&be(structure.size));
        definitions.extend_from_slice(&be(0));
        for (name, kind, offset, reference) in &structure.members
        {
            definitions.extend_from_slice(&name.to_be_bytes());
            let subtype = u8::try_from(offset >> 16).expect("offset fits 18 bits") << 6;
            definitions.extend_from_slice(&[*kind, subtype]);
            let low = u16::try_from(offset & 0xffff).expect("masked to 16 bits");
            definitions.extend_from_slice(&low.to_be_bytes());
            definitions.extend_from_slice(&reference.to_be_bytes());
        }
    }
    index.extend_from_slice(&definitions);
    return index;
}

fn push_chunk(body: &mut Vec<u8>, magic: [u8; 4], content: &[u8])
{
    body.extend_from_slice(&magic);
    body.extend_from_slice(&be(content.len() + 8));
    body.extend_from_slice(content);
}

fn push_checksum(body: &mut Vec<u8>)
{
    let start = body.len();
    push_chunk(body, *b"CHKS", &[0, 0, 0, 0, 0, 0, 0, 0, 0x79, 0x70, 0x70, 0x70]);
    let hash = jooat_digest(jooat_update(CHECKSUM_SEED, body));
    let covered = body.len();
    overwrite(body, start + 8, &be(covered));
    overwrite(body, start + 12, &hash.to_be_bytes());
}

fn overwrite(bytes: &mut [u8], offset: usize, data: &[u8])
{
    bytes
        .get_mut(offset..offset + data.len())
        .expect("fixture range")
        .copy_from_slice(data);
}

fn be(value: usize) -> [u8; 4]
{
    return u32::try_from(value).expect("fixture value fits").to_be_bytes();
}
