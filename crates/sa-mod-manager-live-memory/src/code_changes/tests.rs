use super::*;
use crate::made_up::MadeUp;

/// Where the program of these tests has its code and its fixed values, counted from its beginning.
const CODE: u64 = 0x1000;
const VALUES: u64 = 0x2000;
const HOME: u64 = 0x40_0000;
const MOD: u64 = 0x200_0000;
/// Memory that belongs to no file.
const NOBODYS: u64 = 0x300_0000;

/// A program of 32 bits: `code` at 0x401000 and `values` at 0x402000, which nobody may write to.
fn file(code: &[u8], values: &[u8]) -> Vec<u8>
{
    let mut file = vec![0; 0x800];
    let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(0x3C, &[0x80]);
    put(0x80, b"PE\0\0");
    put(0x86, &2u16.to_le_bytes());
    put(0x94, &0xE0u16.to_le_bytes());
    put(0x98, &0x10Bu16.to_le_bytes());
    put(0x98 + 28, &0x40_0000u32.to_le_bytes());
    for (row, name, address, place, marks) in [(0, b".text\0\0\0", 0x1000u32, 0x400u32, 0x6000_0020u32), (1, b".rdata\0\0", 0x2000, 0x600, 0x4000_0040)]
    {
        let at = 0x98 + 0xE0 + row * 40;
        put(at, name);
        for (index, number) in [0x200, address, 0x200, place, 0, 0, 0, marks].into_iter().enumerate()
        {
            put(at + 8 + index * 4, &number.to_le_bytes());
        }
    }
    put(0x400, code);
    put(0x600, values);
    return file;
}

/// The program runs as its file says, beside a mod and memory that no file is in.
fn running(file: &[u8]) -> MadeUp
{
    let mut space = MadeUp::game(Width::Bits32);
    space.load("game.exe", HOME, 0x3000, true);
    space.load("hook.asi", MOD, 0x1000, true);
    space.load("", NOBODYS, 0x1000, true);
    space.put(HOME + CODE, &file[0x400..0x600]);
    space.put(HOME + VALUES, &file[0x600..0x800]);
    return space;
}

fn found(space: &MadeUp, file: &[u8]) -> Found
{
    return changes(space, &space.modules()[0], file).expect("it can be compared");
}

fn jump(at: u64, to: u64) -> Vec<u8>
{
    let distance = u32::try_from(to.wrapping_sub(at + 5) & 0xFFFF_FFFF).expect("32 bits");
    return [&[0xE9], &distance.to_le_bytes()[..]].concat();
}

/// `push ebp; mov ebp,esp; sub esp,10h; call +0; ret`, over and over.
fn code() -> Vec<u8>
{
    return [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10, 0xE8, 0, 0, 0, 0, 0xC3].repeat(40);
}

#[test]
fn a_program_that_nobody_changed_has_no_changes()
{
    let file = file(&code(), b"1.0");
    assert_eq!(found(&running(&file), &file), Found::default());
}

#[test]
fn a_jump_into_a_mod_names_the_mod()
{
    let file = file(&code(), b"");
    let space = running(&file);
    let at = HOME + CODE + 12;
    space.put(at, &jump(at, MOD + 0x20));
    let found = found(&space, &file);
    let [change] = &found.changes[..] else { panic!("{found:?}") };
    assert_eq!((change.at, change.is_code, change.leads_to, change.module), (at, true, Some(MOD + 0x20), Some(1)));
    assert_eq!(change.before.as_deref().map(|before| return before[0]), Some(0x55));
}

#[test]
fn a_call_that_was_turned_elsewhere_is_told_by_its_address()
{
    let file = file(&code(), b"");
    let space = running(&file);
    // Only the four bytes behind the 0xE8 change.
    let at = HOME + CODE + 6;
    space.put(at + 1, &jump(at, MOD + 0x40)[1..]);
    let found = found(&space, &file);
    assert_eq!(found.changes.len(), 1);
    assert_eq!((found.changes[0].leads_to, found.changes[0].module), (Some(MOD + 0x40), Some(1)));
}

#[test]
fn two_calls_side_by_side_can_lead_to_two_mods()
{
    let file = file(&[0xE8, 0, 0, 0, 0, 0xE8, 0, 0, 0, 0, 0xC3], b"");
    let mut space = running(&file);
    space.load("other.asi", 0x280_0000, 0x1000, true);
    let at = HOME + CODE;
    space.put(at + 1, &jump(at, MOD + 0x40)[1..]);
    space.put(at + 6, &jump(at + 5, 0x280_0010)[1..]);
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at, change.now.len(), change.module)).collect();
    assert_eq!(told, [(at, 5, Some(1)), (at + 5, 5, Some(2))]);
}

#[test]
fn a_stopover_in_memory_of_its_own_is_followed()
{
    let file = file(&code(), b"");
    let space = running(&file);
    let at = HOME + CODE + 24;
    space.put(at, &jump(at, NOBODYS));
    // pushad; call hook; popad; jmp back
    space.put(NOBODYS, &[0x60]);
    let mut call = jump(NOBODYS + 1, MOD + 0x80);
    call[0] = 0xE8;
    space.put(NOBODYS + 1, &call);
    space.put(NOBODYS + 6, &[0x61]);
    space.put(NOBODYS + 7, &jump(NOBODYS + 7, at + 5));
    let found = found(&space, &file);
    assert_eq!((found.changes[0].leads_to, found.changes[0].module), (Some(NOBODYS), Some(1)));
}

/// A stopover as the hooks of many mods make it: it saves everything, calls a function whose address stands
/// behind it, and goes back over a place that stands there too. In between it asks the system something.
#[test]
fn neither_the_way_back_nor_the_system_is_taken_for_the_mod()
{
    let file = file(&code(), b"");
    let mut space = running(&file);
    space.load("clock.dll", 0x500_0000, 0x1000, true);
    space.set_path("clock.dll", "C:/Windows/SysWOW64/clock.dll");
    let at = HOME + CODE + 24;
    space.put(at, &jump(at, NOBODYS));
    let short = |place: u64| return u32::try_from(place).expect("32 bits").to_le_bytes();
    let (hook, back) = (NOBODYS + 0x101, NOBODYS + 0x105);
    let mut stub = [&[0xFF, 0x35][..], &short(back), &[0x54, 0x9C]].concat();
    let mut call = jump(NOBODYS + 8, 0x500_0010);
    call[0] = 0xE8;
    stub.extend(call);
    // call dword ptr [hook]; popfd; pop esp; ret
    stub.extend([&[0xFF, 0x15][..], &short(hook), &[0x9D, 0x5C, 0xC3]].concat());
    space.put(NOBODYS, &stub);
    space.put(hook, &short(MOD + 0x80));
    space.put(back, &short(NOBODYS + 0x200));
    // The instructions that the jump stands on now, and among them one that looks like a way to the system.
    space.put(NOBODYS + 0x200, &[&[0x68][..], &short(0x500_0020)].concat());
    space.put(NOBODYS + 0x205, &jump(NOBODYS + 0x205, at + 5));
    let with_mod = found(&space, &file);
    assert_eq!((with_mod.changes[0].leads_to, with_mod.changes[0].module), (Some(NOBODYS), Some(1)));

    // Without a mod to be found it is nobody, and not the library of the system.
    space.put(hook, &short(NOBODYS + 0x300));
    space.put(NOBODYS + 0x300, &[0xC3]);
    assert_eq!(found(&space, &file).changes[0].module, None);
}

#[test]
fn a_number_in_an_instruction_is_told_with_the_whole_instruction()
{
    // push ebp; mov eax,200h; cmp al,21h; ret
    let file = file(&[0x55, 0xB8, 0, 2, 0, 0, 0x3C, 0x21, 0xC3].repeat(20), b"");
    let space = running(&file);
    let at = HOME + CODE + 9 * 8;
    space.put(at + 3, &[3]);
    space.put(at + 9 + 7, &[0x25]);
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at, change.before.clone().unwrap_or_default(), change.now.clone())).collect();
    assert_eq!(told, [
        (at + 1, vec![0xB8, 0, 2, 0, 0], vec![0xB8, 0, 3, 0, 0]),
        (at + 9 + 6, vec![0x3C, 0x21], vec![0x3C, 0x25]),
    ]);
}

#[test]
fn a_number_that_a_mod_keeps_tells_the_mod_and_a_size_does_not()
{
    // mov ecx,[eax*4+402000h]; push 100h; fld dword ptr [402010h]; ret, with four times nop between them
    let row = [&[0x8B, 0x0C, 0x85, 0, 0x20, 0x40, 0][..], &[0x90; 4], &[0x68, 0, 1, 0, 0], &[0x90; 4], &[0xD9, 0x05, 0x10, 0x20, 0x40, 0], &[0xC3]].concat();
    let file = file(&row.repeat(10), b"");
    let mut space = running(&file);
    // A mod keeps its numbers where no code can run.
    space.load("numbers.asi", 0x280_0000, 0x4000, false);
    let at = HOME + CODE + 27 * 5;
    let short = |place: u64| return u32::try_from(place).expect("32 bits").to_le_bytes();
    space.put(at + 3, &short(0x280_0104));
    space.put(at + 12, &short(0x280_1000));
    space.put(at + 22, &short(0x280_0108));
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at - at, change.leads_to, change.module)).collect();
    assert_eq!(told, [(0, Some(0x280_0104), Some(2)), (11, None, None), (20, Some(0x280_0108), Some(2))]);
}

#[test]
fn a_text_is_told_as_one_and_is_no_address()
{
    let wide = |text: &str| return text.bytes().flat_map(|byte| return [byte, 0]).collect::<Vec<u8>>();
    let values = [&b"my game.exe\0\0\0\0\0"[..], &wide("Vice"), &[0; 8]].concat();
    let file = file(&code(), &values);
    let mut space = running(&file);
    // Its letters are an address in the middle of this file.
    space.load("large.dll", 0x6E65_0000, 0x1_0000, true);
    space.put(HOME + VALUES, b"my open.exe\0");
    space.put(HOME + VALUES + 16, &wide("Vicious"));
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at, change.texts.clone(), change.leads_to)).collect();
    let texts = |before: &str, now: &str| return Some(Texts { before: before.to_string(), now: now.to_string() });
    assert_eq!(told, [
        (HOME + VALUES, texts("my game.exe", "my open.exe"), None),
        (HOME + VALUES + 16, texts("Vice", "Vicious"), None),
    ]);
}

#[test]
fn two_replaced_functions_and_the_value_beside_them_are_three_changes()
{
    let own = u32::try_from(HOME + CODE).expect("32 bits").to_le_bytes();
    let file = file(&code(), &own.repeat(4));
    let mut space = running(&file);
    space.load("other.asi", 0x280_0000, 0x1000, true);
    let short = |place: u64| return u32::try_from(place).expect("32 bits").to_le_bytes();
    space.put(HOME + VALUES, &[&short(MOD + 0x11)[..], &short(0x280_0022), &[1, 2, 3, 4]].concat());
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at - HOME - VALUES, change.now.len(), change.module)).collect();
    assert_eq!(told, [(0, 4, Some(1)), (4, 4, Some(2)), (8, 4, None)]);
}

#[test]
fn an_address_counts_only_where_a_program_keeps_one()
{
    let file = file(&code(), &[7; 16]);
    let space = running(&file);
    space.put(HOME + VALUES + 5, &u32::try_from(MOD + 0x10).expect("32 bits").to_le_bytes());
    let found = found(&space, &file);
    assert_eq!(found.changes.len(), 1);
    assert_eq!((found.changes[0].leads_to, found.changes[0].module), (None, None));
}

#[test]
fn stopovers_that_lead_in_a_circle_lead_to_nobody()
{
    let file = file(&code(), b"");
    let space = running(&file);
    let at = HOME + CODE;
    space.put(at, &jump(at, NOBODYS));
    space.put(NOBODYS, &jump(NOBODYS, NOBODYS + 0x100));
    space.put(NOBODYS + 0x100, &jump(NOBODYS + 0x100, NOBODYS));
    let found = found(&space, &file);
    assert_eq!((found.changes[0].leads_to, found.changes[0].module), (Some(NOBODYS), None));
}

#[test]
fn a_function_in_a_table_of_the_program_can_be_replaced_as_well()
{
    let own = u32::try_from(HOME + CODE).expect("32 bits").to_le_bytes();
    let file = file(&code(), &own.repeat(3));
    let space = running(&file);
    space.put(HOME + VALUES + 4, &u32::try_from(MOD + 0x10).expect("32 bits").to_le_bytes());
    let found = found(&space, &file);
    assert_eq!(found.changes.len(), 1);
    assert_eq!((found.changes[0].is_code, found.changes[0].module), (false, Some(1)));
}

#[test]
fn bytes_that_lead_nowhere_are_a_change_all_the_same()
{
    let file = file(&code(), &1.5f32.to_le_bytes());
    let space = running(&file);
    space.put(HOME + CODE + 6, &[0x90; 5]);
    space.put(HOME + VALUES, &2.5f32.to_le_bytes());
    let found = found(&space, &file);
    let told: Vec<_> = found.changes.iter().map(|change| return (change.at, change.is_code, change.leads_to)).collect();
    assert_eq!(told, [(HOME + CODE + 6, true, None), (HOME + VALUES, false, None)]);
}

#[test]
fn a_packed_program_still_tells_what_leads_out_of_it()
{
    let file = file(&[0x77; 0x200], b"");
    let space = running(&file);
    let mut code = code();
    code.resize(0x200, 0x90);
    space.put(HOME + CODE, &code);
    let at = HOME + CODE + 36;
    space.put(at, &jump(at, MOD + 0x30));
    let found = found(&space, &file);
    assert_eq!(found.packed, [".text"]);
    assert_eq!(found.changes.len(), 1, "{found:?}");
    assert_eq!((found.changes[0].at, found.changes[0].before.as_ref(), found.changes[0].module), (at, None, Some(1)));
}

#[test]
fn a_file_that_is_not_the_program_is_refused()
{
    let good = file(&code(), b"");
    let space = running(&good);
    assert!(changes(&space, &space.modules()[0], b"no program").is_err());
    let mut other = good;
    other[0x98..0x9A].copy_from_slice(&0x20Bu16.to_le_bytes());
    assert!(changes(&space, &space.modules()[0], &other).is_err());
}

/// Every file that this very program loaded: none of them was changed by a mod, so whatever is found
/// here is something the system does that is not understood.
#[cfg(windows)]
#[test]
fn the_files_of_a_real_program_are_as_the_system_loaded_them()
{
    use crate::system::{Access, RunningProgram};
    let program = RunningProgram::open(std::process::id(), Access::Read).expect("this program");
    let own = &program.modules()[0];
    let file = std::fs::read(&own.path).expect("its file");
    let found = changes(&program, own, &file).expect("it can be compared");
    assert_eq!(found.packed, Vec::<String>::new());
    let code: Vec<&Change> = found.changes.iter().filter(|change| return change.is_code).collect();
    assert!(code.is_empty(), "{code:x?}");
}
