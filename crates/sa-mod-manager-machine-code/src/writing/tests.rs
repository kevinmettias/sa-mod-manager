use super::*;
use crate::reading::instructions;

const AT: u64 = 0x40_1000;

fn written(text: &str, width: Width) -> Result<String, String>
{
    let naming = Naming { place_of: &|name| return (name == "health").then_some(0xB7_CE50), numbers: PlainNumbers::Hex };
    let bytes = instruction_bytes(text, AT, width, &naming)?;
    return Ok(bytes.iter().map(|byte| return format!("{byte:02X}")).collect::<Vec<_>>().join(" "));
}

#[test]
fn text_is_written_as_the_shortest_instruction()
{
    let cases = [
        ("nop", "90"),
        ("ret", "C3"),
        ("retn 8", "C2 08 00"),
        ("push ebp", "55"),
        ("push 5", "6A 05"),
        ("push FFFFFFFF", "6A FF"),
        ("push 12345678", "68 78 56 34 12"),
        ("mov ebp,esp", "89 E5"),
        ("mov eax,1", "B8 01 00 00 00"),
        ("mov eax,[health]", "A1 50 CE B7 00"),
        ("mov ecx,[0xB6F5F0]", "8B 0D F0 F5 B6 00"),
        ("mov dword ptr [eax+540],(float)100", "C7 80 40 05 00 00 00 00 C8 42"),
        ("mov [eax],5", "C7 00 05 00 00 00"),
        ("mov byte ptr [eax],5", "C6 00 05"),
        ("mov [esi+ecx*4-8],al", "88 44 8E F8"),
        ("add esp,8", "83 C4 08"),
        ("add eax,1000", "05 00 10 00 00"),
        ("sub ecx,eax", "29 C1"),
        ("lea eax,[ebp]", "8D 45 00"),
        ("jmp 401007", "EB 05"),
        ("jmp 500000", "E9 FB EF 0F 00"),
        ("jz 401012", "74 10"),
        ("call 401105", "E8 00 01 00 00"),
        ("call [eax+10]", "FF 50 10"),
        ("fld dword ptr [eax]", "D9 00"),
        ("fstp st(1)", "DD D9"),
        ("rep movsd", "F3 A5"),
        ("mov eax,fs:[0]", "64 A1 00 00 00 00"),
        ("movss xmm0,[eax]", "F3 0F 10 00"),
        ("setz al", "0F 94 C0"),
        ("int3", "CC"),
        ("shl eax,1", "D1 E0"),
        ("lock inc dword ptr [eax]", "F0 FF 00"),
    ];
    for (text, bytes) in cases
    {
        assert_eq!(written(text, Width::Bits32).as_deref(), Ok(bytes), "{text}");
    }
}

#[test]
fn a_64_bit_program_has_its_own_forms()
{
    let cases = [
        ("push rbx", "53"),
        ("mov rax,[401107]", "48 8B 05 00 01 00 00"),
        ("mov rax,123456789ABC", "48 B8 BC 9A 78 56 34 12 00 00"),
        ("mov rcx,1", "48 C7 C1 01 00 00 00"),
        ("sub rsp,28", "48 83 EC 28"),
        ("mov [rsp+8],r9", "4C 89 4C 24 08"),
        ("jmp 401007", "EB 05"),
    ];
    for (text, bytes) in cases
    {
        assert_eq!(written(text, Width::Bits64).as_deref(), Ok(bytes), "{text}");
    }
    assert!(written("push rbx", Width::Bits32).is_err());
    assert!(written("jmp 7FF600000000", Width::Bits64).is_err(), "too far for a jump");
}

#[test]
fn a_leap_that_is_too_far_has_its_whole_address_behind_it()
{
    let naming = Naming { place_of: &|name| return (name == "hook.asi").then_some(0x7FFB_0000_0000), numbers: PlainNumbers::Hex };
    let far = |text: &str, width: Width| return far_leap_bytes(text, width, &naming);
    assert!(instruction_bytes("jmp hook.asi+10", AT, Width::Bits64, &naming).is_err());
    let address = 0x7FFB_0000_0010_u64.to_le_bytes();
    let jump = far("jmp hook.asi+10", Width::Bits64).expect("a jump");
    assert_eq!((jump.len(), &jump[..6], &jump[6..]), (14, &[0xFF, 0x25, 0, 0, 0, 0][..], &address[..]));
    let call = far("call hook.asi+10", Width::Bits64).expect("a call");
    assert_eq!((call.len(), &call[8..]), (16, &address[..]));
    for (other, width) in [("jmp rax", Width::Bits64), ("jmp [hook.asi]", Width::Bits64), ("je hook.asi", Width::Bits64), ("jmp none.asi", Width::Bits64), ("jmp hook.asi", Width::Bits32)]
    {
        assert_eq!(far(other, width), None, "{other}");
    }
}

#[test]
fn what_is_no_instruction_is_refused_in_words()
{
    for (text, why) in [
        ("move eax,1", "no instruction"),
        ("mov eax", "cannot be used"),
        ("mov eax,nothing", "neither a number nor a name"),
        ("mov eax,[ebx", "closing bracket"),
        ("mov eax,ebx+4", "brackets"),
        ("mov eax,", "missing"),
        ("mov eax,[ebx+ecx+edx]", "more registers"),
        ("mov eax,[ebx-ecx]", "only be added"),
        ("movzx eax,[ebx]", "how much memory"),
    ]
    {
        let refused = written(text, Width::Bits32).expect_err(text);
        assert!(refused.contains(why), "{text}: {refused}");
    }
}

/// Every instruction that this can read, it can write: the text of it gives an
/// instruction with the same text.
#[test]
fn what_is_read_can_be_written_again()
{
    let naming = Naming { place_of: &|_| return None, numbers: PlainNumbers::Decimal };
    let mut number = 7_u64;
    for width in [Width::Bits32, Width::Bits64]
    {
        let (mut tried, mut faults) = (0_u32, Vec::new());
        for first in 0..=0xFF_u8
        {
            for second in 0..=0xFF_u8
            {
                number = number.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let mut bytes = vec![first, second];
                bytes.extend((number >> 16).to_le_bytes());
                let read = instructions(&bytes, AT, width, 1);
                let text = &read[0].text;
                // Far calls, the 16 bit forms and what no program for Windows uses have a text of their own.
                let is_far = text.contains("0x") && text.contains(':') && !text.contains('[');
                let is_common = !["db ", "bnd", "far", "fword", "tbyte", "notrack", "xacquire", "xrelease", "data16", "addr", "hint", "o16", "o32"].iter().any(|word| return text.contains(word));
                let has_plain_registers = !text.contains("[bx") && !text.contains("[bp") && !text.contains("[si") && !text.contains("[di");
                // These have two texts for the same thing, or are only there for processors not made yet.
                let is_same = (text.starts_with("xchg") && !text.contains('[')) || ["st(0),st", "nop [", "nop e", "nop r", "nop a", "nop word", "nop dword", "nop qword", "xbegin", "fstpnce"].iter().any(|word| return text.contains(word));
                let is_short_prefix = matches!(first, 0x26 | 0x2E | 0x36 | 0x3E | 0x64..=0x67 | 0xF0 | 0xF2 | 0xF3 | 0x40..=0x4F | 0xC4 | 0xC5 | 0x62);
                if !is_common || is_far || is_same || !has_plain_registers || is_short_prefix
                {
                    continue;
                }
                tried += 1;
                let again = instruction_bytes(text, AT, width, &naming).map(|bytes| return instructions(&bytes, AT, width, 1)[0].text.clone());
                let without_one = |text: &str| return text.replace("*1+", "+").replace("*1-", "-");
                if again.as_deref().map(without_one) != Ok(without_one(text))
                {
                    faults.push(format!("{text} -> {again:?}"));
                }
            }
        }
        faults.sort();
        faults.dedup_by_key(|fault| return fault.split(' ').next().unwrap_or_default().to_string());
        assert!(tried > 20_000, "{tried}");
        assert!(faults.is_empty(), "{} of {tried}: {faults:#?}", faults.len());
    }
}
