//! Tests for the way to a crash, with small programs and dumps that are made for them.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use super::*;
use crate::test_support::test_fixture_root;

const GAME_AT: u32 = 0x0040_0000;
const WINGS_AT: u32 = 0x1000_0000;
/// Where the thread has its stack.
const STACK_AT: u32 = 0x0010_0000;
const CODE_AT: usize = 0x1000;
/// `call` five bytes long, and one of two bytes over a register.
const NEAR_CALL: [u8; 5] = [0xE8, 0, 0, 0, 0];
const CALL_EAX: [u8; 2] = [0xFF, 0xD0];

fn put(bytes: &mut [u8], at: usize, value: &[u8])
{
    bytes[at..at + value.len()].copy_from_slice(value);
}

/// A program of 32 bits with one part, which begins at 0x1000 and has this code.
fn program(base: u32, stamp: u32, code: &[(usize, &[u8])]) -> Vec<u8>
{
    const HEADER: usize = 0x40;
    const OPTIONAL: usize = HEADER + 24;
    const SECTION: usize = OPTIONAL + 224;
    let mut file = vec![0_u8; 0x600];
    put(&mut file, 0, b"MZ");
    put(&mut file, 0x3C, &(HEADER as u32).to_le_bytes());
    put(&mut file, HEADER, b"PE\0\0");
    put(&mut file, HEADER + 4, &0x14C_u16.to_le_bytes());
    put(&mut file, HEADER + 6, &1_u16.to_le_bytes());
    put(&mut file, HEADER + 8, &stamp.to_le_bytes());
    put(&mut file, HEADER + 20, &224_u16.to_le_bytes());
    put(&mut file, OPTIONAL, &0x10B_u16.to_le_bytes());
    put(&mut file, OPTIONAL + 28, &base.to_le_bytes());
    put(&mut file, SECTION, b".text");
    for (at, value) in [(8, 0x400_u32), (12, CODE_AT as u32), (16, 0x400), (20, 0x200), (36, 0x6000_0020)]
    {
        put(&mut file, SECTION + at, &value.to_le_bytes());
    }
    for (at, value) in code
    {
        put(&mut file, 0x200 + at - CODE_AT, value);
    }
    return file;
}

/// A dump of a program of 32 bits that crashed at `address`: its loaded files with their stamps, and its stack.
fn dump(address: u32, modules: &[(&Path, u32, u32)], stack: &[u32]) -> Vec<u8>
{
    let mut bytes = vec![0_u8; 32 + 4 * 12];
    let mut streams = Vec::new();
    streams.push((SYSTEM_INFO_STREAM, bytes.len()));
    bytes.extend([0_u8; 8]);
    let context = bytes.len();
    let mut registers = vec![0_u8; 716];
    put(&mut registers, 0xC4, &STACK_AT.to_le_bytes());
    put(&mut registers, 0xB0, &0x1234_u32.to_le_bytes());
    bytes.extend(registers);
    streams.push((EXCEPTION_STREAM, bytes.len()));
    let mut exception = vec![0_u8; 168];
    put(&mut exception, 0, &7_u32.to_le_bytes());
    put(&mut exception, 24, &u64::from(address).to_le_bytes());
    put(&mut exception, 164, &(context as u32).to_le_bytes());
    bytes.extend(exception);
    let stack_place = bytes.len();
    bytes.extend(stack.iter().flat_map(|word| return word.to_le_bytes()));
    streams.push((THREAD_LIST_STREAM, bytes.len()));
    let mut threads = vec![0_u8; 4 + 2 * THREAD_ENTRY_BYTES];
    put(&mut threads, 0, &2_u32.to_le_bytes());
    // The first thread is another one.
    put(&mut threads, 4, &6_u32.to_le_bytes());
    let of_crash = 4 + THREAD_ENTRY_BYTES;
    put(&mut threads, of_crash, &7_u32.to_le_bytes());
    put(&mut threads, of_crash + 24, &u64::from(STACK_AT).to_le_bytes());
    put(&mut threads, of_crash + 32, &(stack.len() as u32 * 4).to_le_bytes());
    put(&mut threads, of_crash + 36, &(stack_place as u32).to_le_bytes());
    bytes.extend(threads);
    let names: Vec<usize> = modules.iter().map(|(path, _, _)| {
        let at = bytes.len();
        let letters: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
        bytes.extend((letters.len() as u32 * 2).to_le_bytes());
        bytes.extend(letters.iter().flat_map(|letter| return letter.to_le_bytes()));
        return at;
    }).collect();
    streams.push((MODULE_LIST_STREAM, bytes.len()));
    bytes.extend((modules.len() as u32).to_le_bytes());
    for ((_, base, stamp), name) in modules.iter().zip(names)
    {
        let mut entry = [0_u8; 108];
        put(&mut entry, 0, &u64::from(*base).to_le_bytes());
        put(&mut entry, 8, &0x2000_u32.to_le_bytes());
        put(&mut entry, 16, &stamp.to_le_bytes());
        put(&mut entry, 20, &(name as u32).to_le_bytes());
        bytes.extend(entry);
    }
    put(&mut bytes, 0, b"MDMP");
    put(&mut bytes, 8, &(streams.len() as u32).to_le_bytes());
    put(&mut bytes, 12, &32_u32.to_le_bytes());
    for (index, (kind, at)) in streams.into_iter().enumerate()
    {
        put(&mut bytes, 32 + index * 12, &kind.to_le_bytes());
        put(&mut bytes, 40 + index * 12, &(at as u32).to_le_bytes());
    }
    return bytes;
}

struct Fixture
{
    root: PathBuf,
}

impl Fixture
{
    fn new(name: &str) -> Self
    {
        let root = test_fixture_root(name);
        std::fs::create_dir_all(&root).expect("a folder");
        // `mov eax,[ecx+4]` crashes, and calls end at 0x1025, 0x1042 and 0x1065.
        std::fs::write(root.join("game.exe"), program(GAME_AT, 11, &[(0x1010, &[0x8B, 0x41, 4]), (0x1020, &NEAR_CALL), (0x1040, &CALL_EAX)])).expect("the game");
        std::fs::write(root.join("wings.asi"), program(WINGS_AT, 22, &[(0x1060, &NEAR_CALL)])).expect("the mod");
        return Self { root };
    }

    fn way(&self, address: u32, wings_stamp: u32, stack: &[u32]) -> CrashWay
    {
        let path = self.root.join("crash.dmp");
        std::fs::write(&path, dump(address, &[(&self.root.join("game.exe"), GAME_AT, 11), (&self.root.join("wings.asi"), WINGS_AT, wings_stamp)], stack)).expect("the dump");
        return read_way(&path, &|module, program| {
            return if module == program { CrashedIn::GameProgram } else { CrashedIn::GameFile("wings.asi".to_string()) };
        }).expect("the dump reads");
    }
}

impl Drop for Fixture
{
    fn drop(&mut self)
    {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn places(way: &CrashWay) -> Vec<String>
{
    return way.callers.iter().map(CallPlace::place).collect();
}

#[test]
fn only_what_follows_a_call_is_a_step_of_the_way()
{
    let fixture = Fixture::new("crash-way");
    // A number, a place in the code that follows no call, three that do, one in the head of the program, and nothing.
    let stack = [5, GAME_AT + 0x1012, WINGS_AT + 0x1065, GAME_AT + 0x1042, GAME_AT + 0x10, GAME_AT + 0x1025, 0xFFFF_FFFF];
    let way = fixture.way(GAME_AT + 0x1010, 22, &stack);
    assert_eq!(way.instruction.as_deref(), Some("mov eax,[ecx+0x4]"));
    assert_eq!(way.registers.iter().find(|(name, _)| return name == "eax").map(|(_, value)| return *value), Some(0x1234));
    assert_eq!(places(&way), ["wings.asi+0x1065", "game.exe+0x1042", "game.exe+0x1025"]);
    assert_eq!(way.files().iter().map(|place| return place.module.as_str()).collect::<Vec<_>>(), ["wings.asi", "game.exe"], "each file once");
    assert!(way.ring.is_none() && way.unknown.is_empty(), "{way:?}");
}

#[test]
fn files_that_call_each_other_again_and_again_are_told_as_a_ring()
{
    let fixture = Fixture::new("crash-ring");
    let mut stack = vec![GAME_AT + 0x1042];
    (0..300).for_each(|_| stack.extend([WINGS_AT + 0x1065, 1, GAME_AT + 0x1042]));
    stack.extend([GAME_AT + 0x1025, 9]);
    let way = fixture.way(0x7000_0000, 22, &stack);
    let ring = way.ring.as_ref().expect("a ring");
    assert_eq!(ring.places.iter().map(CallPlace::place).collect::<Vec<_>>(), ["game.exe+0x1042", "wings.asi+0x1065"]);
    assert_eq!((ring.times, ring.has_used_it_up), (301, false), "there was room left");
    assert_eq!(places(&way), ["game.exe+0x1025"], "only what was before the ring");
    assert_eq!(way.instruction, None, "it crashed where there is no file");
    assert!(way.in_lines().iter().any(|line| return line.starts_with("called again and again, 301 times: ")), "{:?}", way.in_lines());

    let mut full = vec![0; 1];
    (0..120_000).for_each(|_| full.extend([WINGS_AT + 0x1065, 1]));
    assert!(fixture.way(0x7000_0000, 22, &full).ring.is_some_and(|ring| return ring.has_used_it_up && ring.places.len() == 1));
}

/// Another version of a file has other code at the place, so nothing can be said about it.
#[test]
fn a_file_that_has_changed_since_is_named_and_not_guessed_about()
{
    let fixture = Fixture::new("crash-changed");
    let way = fixture.way(GAME_AT + 0x1010, 99, &[WINGS_AT + 0x1065, GAME_AT + 0x1025]);
    assert_eq!((places(&way), way.unknown), (vec!["game.exe+0x1025".to_string()], vec!["wings.asi".to_string()]));
}

#[test]
fn a_file_that_is_no_dump_says_so()
{
    let root = test_fixture_root("crash-no-dump");
    std::fs::create_dir_all(&root).expect("a folder");
    std::fs::write(root.join("text.dmp"), b"only a text, and longer than the head of a dump is").expect("a file");
    let refused = read_way(&root.join("text.dmp"), &|_, _| return CrashedIn::NoFile).expect_err("it is none");
    assert!(refused.contains("is not a minidump"), "{refused}");
    std::fs::remove_dir_all(&root).expect("the folder goes away");
}
