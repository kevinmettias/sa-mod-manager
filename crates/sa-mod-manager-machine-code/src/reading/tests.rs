use super::*;

/// `mov ecx,[0xB6F5F0]`, `test ecx,ecx`, `je +5`, `call`, `ret`
const LITTLE_FUNCTION: [u8; 16] = [0x8B, 0x0D, 0xF0, 0xF5, 0xB6, 0x00, 0x85, 0xC9, 0x74, 0x05, 0xE8, 0x10, 0x00, 0x00, 0x00, 0xC3];

#[test]
fn bytes_are_read_as_instructions()
{
    let found = instructions(&LITTLE_FUNCTION, 0x40_1000, Width::Bits32, 100);
    let shown: Vec<(u64, &str, Flow)> = found.iter().map(|one| return (one.at, one.text.as_str(), one.flow)).collect();
    assert_eq!(shown, [
        (0x40_1000, "mov ecx,[0xB6F5F0]", Flow::Next),
        (0x40_1006, "test ecx,ecx", Flow::Next),
        (0x40_1008, "je 0x40100F", Flow::Branch),
        (0x40_100A, "call 0x40101F", Flow::Call),
        (0x40_100F, "ret", Flow::Return),
    ]);
    assert_eq!(found[0].memory, Some(0xB6_F5F0));
    assert_eq!(found[3].target, Some(0x40_101F));
    assert_eq!(instructions(&LITTLE_FUNCTION, 0, Width::Bits32, 2).len(), 2);
}

#[test]
fn the_place_that_a_64_bit_program_counts_from_itself_is_written_out()
{
    let found = instructions(&[0x48, 0x8B, 0x05, 0x10, 0x00, 0x00, 0x00], 0x1_4000_1000, Width::Bits64, 1);
    assert_eq!(found[0].text, "mov rax,[0x140001017]");
    assert_eq!(found[0].memory, Some(0x1_4000_1017));
}

#[test]
fn a_byte_that_is_no_instruction_stands_alone()
{
    let found = instructions(&[0x0F, 0xFF, 0x90], 0x10, Width::Bits64, 10);
    assert_eq!(found.last().map(|one| return (one.at, one.text.as_str())), Some((0x12, "nop")));
    assert!(found[0].text.starts_with("db "), "{found:?}");
    let cut = instructions(&[0xE8, 0x10], 0, Width::Bits32, 10);
    assert_eq!(cut.iter().map(|one| return one.bytes.len()).sum::<usize>(), 2);
}

#[test]
fn the_instructions_before_a_place_are_found()
{
    let end = 0x40_1000 + 0xF;
    let starts = starts_before(&LITTLE_FUNCTION[..15], end, Width::Bits32, 3);
    assert_eq!(starts, [0x40_1006, 0x40_1008, 0x40_100A]);
    assert_eq!(starts_before(&[], 0x10, Width::Bits32, 3), [] as [u64; 0]);
}

#[test]
fn a_pattern_leaves_open_what_another_version_has_elsewhere()
{
    let found = instructions(&LITTLE_FUNCTION, 0x40_1000, Width::Bits32, 100);
    assert_eq!(pattern_of(&found), "8B 0D ?? ?? ?? ?? 85 C9 74 05 E8 ?? ?? ?? ?? C3");
}
