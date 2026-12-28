use super::*;
use crate::made_up::MadeUp;
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::reading::instructions;

/// `sub [eax+10],ecx`, `mov edx,[eax+10]`, `ret`, in a sea of `int3`.
const DAMAGE: [u8; 7] = [0x29, 0x48, 0x10, 0x8B, 0x50, 0x10, 0xC3];
const CODE: u64 = 0x40_0300;

fn game() -> MadeUp
{
    let game = MadeUp::game(Width::Bits32);
    game.put(0x40_0000, &[0xCC; 0x1000]);
    game.put(CODE, &DAMAGE);
    return game;
}

fn shown(game: &MadeUp, at: u64, count: usize) -> Vec<String>
{
    let bytes = game.bytes(at, 64).expect("there");
    return instructions(&bytes, at, Width::Bits32, count).into_iter().map(|one| return one.text).collect();
}

/// As such scripts are written: find the place, jump to new code, and back.
const NO_DAMAGE: &str = r"
{ Game   : game.exe
  Version: 1.0 }
[ENABLE]
aobscanmodule(damage,game.exe,29 48 10 8B 50 10) // should be unique
alloc(newmem,$1000,damage)
alloc(factor,4)
registersymbol(factor)
registersymbol(damage)
label(code)
label(return)

factor:
  dd (float)0.5

newmem:
  cmp ecx,#100
  jle code
  mov ecx,64
code:
  sub [eax+10],ecx
  mov edx,[eax+10]
  jmp return

damage:
  jmp newmem
  nop
return:

[DISABLE]
damage:
  db 29 48 10 8B 50 10
unregistersymbol(damage)
dealloc(newmem)
";

#[test]
fn a_script_finds_its_place_and_can_be_switched_off()
{
    let game = game();
    let applied = switch_on(&game, NO_DAMAGE, &Names::new()).expect("switched on");
    let new = applied.reserved["newmem"];
    assert_eq!(shown(&game, CODE, 2), [format!("jmp 0x{new:X}"), "nop".to_string()]);
    assert_eq!(shown(&game, new, 6), [
        "cmp ecx,0x64".to_string(),
        format!("jle 0x{:X}", new + 10),
        "mov ecx,0x64".to_string(),
        "sub [eax+0x10],ecx".to_string(),
        "mov edx,[eax+0x10]".to_string(),
        format!("jmp 0x{:X}", CODE + 6),
    ]);
    assert_eq!(game.bytes(applied.shared["factor"], 4), Some(0.5_f32.to_le_bytes().to_vec()));
    assert_eq!(applied.shared["damage"], CODE);
    assert_eq!(game.stretch_count(), 4);
    switch_off(&game, NO_DAMAGE, &Names::new(), &applied).expect("switched off");
    assert_eq!(game.bytes(CODE, 7), Some(DAMAGE.to_vec()));
    assert_eq!(game.stretch_count(), 2, "what was reserved is given back");
}

#[test]
fn a_script_that_does_not_say_how_is_undone_all_the_same()
{
    let game = game();
    let script = "game.exe+300:\n  nop 3\n  xor edx,edx\n";
    let applied = switch_on(&game, script, &Names::new()).expect("switched on");
    assert_eq!(shown(&game, CODE, 4), ["nop", "nop", "nop", "xor edx,edx"]);
    assert_eq!(applied.changes, [Changed { at: CODE, before: DAMAGE[..5].to_vec(), after: vec![0x90, 0x90, 0x90, 0x31, 0xD2] }]);
    switch_off(&game, script, &Names::new(), &applied).expect("switched off");
    assert_eq!(game.bytes(CODE, 7), Some(DAMAGE.to_vec()));
}

#[test]
fn a_script_with_a_fault_changes_nothing()
{
    let cases = [
        ("game.exe+300:\n nop 3\n move eax,1", "line 3: `move` is no instruction"),
        ("alloc(mem,100)\nmem:\n jmp nowhere", "line 3"),
        ("nop 3", "where to write"),
        ("aobscanmodule(x,game.exe,12 34 56 78)\nx:\n nop 1", "another version"),
        ("aobscanmodule(x,none.dll,90)\nx:\n nop 1", "has not loaded"),
        ("assert(game.exe+300,29 49)\ngame.exe+300:\n nop 1", "another version"),
        ("registersymbol(mine)\ngame.exe+300:\n nop 1", "never given a place"),
        ("alloc(mem,0)", "0 bytes"),
        ("dealloc(mem)", "no memory that this script reserved"),
        ("game.exe+300:\n{$lua}\nprint(1)", "Lua"),
        ("game.exe+300:\n { nop", "no end"),
        ("game.exe+300:\n db", "nothing to write"),
        ("game.exe+300:\n db 1FF", "does not fit"),
        ("createthread(x)", "not done here"),
        ("game.exe+300:\nlabel(a)\na:\n nop 1\na:\n nop 1", "twice"),
        ("game.exe+300:\n nop 1\n900000000:\n nop 1", "nothing can be read"),
    ];
    for (script, why) in cases
    {
        let game = game();
        let refused = switch_on(&game, script, &Names::new()).expect_err(script);
        assert!(refused.contains(why), "{script}: {refused}");
        assert_eq!(game.bytes(CODE, 7), Some(DAMAGE.to_vec()), "{script}");
        assert_eq!(game.stretch_count(), 2, "{script}");
    }
}

#[test]
fn data_names_and_unnamed_labels_are_written()
{
    let game = game();
    let script = "define(where,game.exe+400)
label(table)
where:
@@:
  dec ecx
  jnz @b
  je @f
  mov eax,[table]
@@:
  ret
table:
  db 'CJ',0 FF
  dw 1234 -1
  dd table #10 (int)11
  dq 1
  readmem(game.exe+300,3)
";
    switch_on(&game, script, &Names::new()).expect("switched on");
    assert_eq!(shown(&game, 0x40_0400, 5), ["dec ecx", "jne 0x400400", "je 0x40040A", "mov eax,[0x40040B]", "ret"]);
    let expected = [b"CJ\0\xFF\x34\x12\xFF\xFF".as_slice(), &0x40_040B_u32.to_le_bytes(), &10_u32.to_le_bytes(), &11_u32.to_le_bytes(), &1_u64.to_le_bytes(), &DAMAGE[..3]].concat();
    assert_eq!(game.bytes(0x40_040B, expected.len()), Some(expected));
}

#[test]
fn a_script_is_checked_without_a_program()
{
    assert_eq!(check(NO_DAMAGE), Ok(()));
    assert!(check("// nothing").expect_err("empty").contains("does nothing"));
    assert!(check("alloc(mem)").expect_err("no size").contains("missing"));
}

#[test]
fn a_far_jump_in_a_64_bit_program_needs_near_memory()
{
    let game = MadeUp::game(Width::Bits64);
    game.put(CODE, &[0x90; 16]);
    let script = "alloc(mem,100,game.exe+300)\nmem:\n mov rax,[game.exe+500]\n jmp game.exe+305\ngame.exe+300:\n jmp mem\n";
    let applied = switch_on(&game, script, &Names::new()).expect("switched on");
    let bytes = game.bytes(applied.reserved["mem"], 16).expect("there");
    assert_eq!(instructions(&bytes, applied.reserved["mem"], Width::Bits64, 1)[0].text, "mov rax,[0x400500]");
}
