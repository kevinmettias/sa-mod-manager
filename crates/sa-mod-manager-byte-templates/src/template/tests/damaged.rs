//! Templates and files that make no sense: whatever they are, a run comes to an end.

use super::*;
use std::time::{Duration, Instant};

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice
{
    fn roll(&mut self, below: usize) -> usize
    {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        return usize::try_from(self.0 % u64::try_from(below.max(1)).expect("a small number")).expect("a small number");
    }

    fn byte(&mut self) -> u8
    {
        return u8::try_from(self.roll(256)).expect("a byte");
    }
}

/// Whole templates of both languages, and a file for each.
fn known() -> Vec<(&'static str, Dialect, Vec<u8>)>
{
    return vec![
        (patterns::PNG, Dialect::Pattern, png()),
        (patterns::IMG, Dialect::Pattern, img()),
        (patterns::ZIP, Dialect::Pattern, zip()),
        (patterns::WAV, Dialect::Pattern, wav()),
        (templates::PNG, Dialect::Template, png()),
        (templates::BMP, Dialect::Template, bmp()),
        (templates::ZIP, Dialect::Template, zip()),
        (templates::IMG, Dialect::Template, img()),
        (MANY_THINGS, Dialect::Pattern, png()),
        (MANY_OTHER_THINGS, Dialect::Template, png()),
    ];
}

/// A little of everything, so that a damaged copy of it reaches all of the machine.
const MANY_THINGS: &str = r#"
#pragma endian big
#define SIZE 4
import std.mem;
namespace a { enum Kind : u8 { A, B = 5 ... 9, C }; fn less(auto x, u32 y = 1) { return x - y; }; }
bitfield Bits { a : 3; padding : 2; signed b : 3; a::Kind kind : 8; if (a > 2) { c : 16; } };
struct Node<T, auto N> { T value[N]; if (N > 1) { Node<T, N - 1> *next : u8 [[pointer_base("base")]]; } else break; };
fn base(u128 at) { return at % 7; };
union Both { u32 whole; char text[SIZE]; } [[format("shown"), color("FF00FF")]];
fn shown(ref auto both) { return std::format("{:#x} {}", both.whole, both.text); };
struct Row { u8 n; u16 cells[n % 5]; str s = "x"; s += std::string::to_string(n); match (n) { (1 ... 3): u8 few; (_): u16 many; } };
Row rows[while($ < 60)] @ 1;
Node<u16, 3> nodes[2] @ 0;
Bits bits @ $[3] % 16; Both both @ 8;
u32 list[8]; for (u32 i = 0, i < 8, i += 1) { list[i] = a::less(i * 3) << i; }
try { std::assert(list[2] == 5, "five"); u64 far @ 1 << 40; } catch { std::print("{:>8} {}", list[3], sizeof(Row)); }
char name[] @ 12; type::LEB128 leb @ 5; type::time32_t when @ 20;
std::print("{} {}", std::mem::find_string(0, "IDAT"), rows[1].n ? parentless(2) : $);
fn parentless(u8 deep) { if (deep == 0) return 0; return parentless(deep - 1) + 1; };
"#;

const MANY_OTHER_THINGS: &str = r#"
#define SIZE 4
typedef enum <uchar> Kind { A, B = 5, C } KIND;
typedef struct (int n) { uchar count; if (count > n) { ushort cells[count % 5]; } else char text[SIZE]; } PART <read=ShowPart, bgcolor=cLtBlue>;
string ShowPart(PART &part) { string s; SPrintf(s, "%d %s", part.count, exists(part.text) ? part.text : "none"); return s; }
int Sum(int list[], int count) { local int i, sum; for (i = 0; i < count; i++) sum += list[i]; return sum; }
BigEndian();
struct { uint a : 4; uint b : 20; KIND kind : 8; } bits <comment="some bits">;
local int list[5] = { 1, 2, 3 }; local int i = 0;
do { PART part(i); i++; if (i == 3) continue; } while (i < 6 && !FEof());
switch (ReadUByte(FTell()) & 3) { case 0: case 1: uchar few; break; case 2: ushort more; default: uint most; }
union { uint whole; uchar bytes[4]; } both[2] <optimize=false>;
Printf("%s %d %d\n", Str("%x", both[1].whole), Sum(list, 5), sizeof(part[0]) + startof(both));
FSeek(FindFirst("IDAT")); string rest <format=hex>; KIND kind; time_t when;
local string all = SubStr("abcdef", 1, 3) + "x"; all[1] = 'y'; Printf("%s %d", all, Strlen(all));
"#;

/// Every template is given little to work with, since a debug build is slow.
fn little() -> RunOptions
{
    return RunOptions { most_fields: 3000, most_steps: 60_000, most_depth: 64, ..RunOptions::default() };
}

/// Runs whatever that is, and asks for all there is to know about what it found.
fn try_out(text: &str, dialect: Dialect, bytes: &[u8]) -> bool
{
    let Ok(template) = Template::parse(text, dialect, &NoIncludes) else
    {
        return false;
    };
    let outcome = template.run(&bytes, &little());
    for walked in outcome.walk()
    {
        std::hint::black_box(walked.field.shown_value(&bytes));
    }
    for at in (0..u64::try_from(bytes.len()).expect("small")).chain([u64::MAX])
    {
        let path = outcome.field_at(at);
        assert!(path.windows(2).all(|pair| return pair[0].children.iter().any(|child| return std::ptr::eq(child, pair[1]))));
    }
    return true;
}

#[test]
fn the_known_templates_run_before_they_are_damaged()
{
    for (text, dialect, bytes) in known()
    {
        found(text, dialect, &bytes);
    }
}

#[test]
fn a_damaged_file_ends_like_any_other()
{
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for (text, dialect, bytes) in known()
    {
        for _ in 0..60
        {
            let mut damaged = bytes.clone();
            for _ in 0..=dice.roll(6)
            {
                let at = dice.roll(damaged.len());
                match dice.roll(5)
                {
                    0 => damaged.truncate(at),
                    1 => damaged.splice(at..at, [0xFF; 4]).for_each(drop),
                    2 => damaged.iter_mut().skip(at).take(4).for_each(|byte| *byte = 0xFF),
                    _ => damaged.iter_mut().skip(at).take(1).for_each(|byte| *byte = dice.byte()),
                }
            }
            assert!(try_out(text, dialect, &damaged));
        }
        let noise: Vec<u8> = (0..300).map(|_| return dice.byte()).collect();
        try_out(text, dialect, &noise);
        try_out(text, dialect, &[]);
        try_out(text, dialect, &[0; 300]);
        try_out(text, dialect, &[0xFF; 300]);
    }
}

/// Cuts the known templates off and mixes their words up. Gives back how many still ran.
pub fn mix_up(seed: u64, rounds: usize) -> usize
{
    let mut dice = Dice(seed);
    let mut ran = 0;
    for (text, dialect, bytes) in known()
    {
        for _ in 0..rounds / 6
        {
            let cut: String = text.chars().take(dice.roll(text.len())).collect();
            ran += usize::from(try_out(&cut, dialect, &bytes));
        }
        // The words of the template, and now and then one from the other language or a mark.
        let words: Vec<&str> = text.split_inclusive(|character: char| return !character.is_alphanumeric()).collect();
        for _ in 0..rounds
        {
            let mut mixed = words.clone();
            for _ in 0..=dice.roll(3)
            {
                let (from, to) = (dice.roll(mixed.len()), dice.roll(mixed.len()));
                match dice.roll(6)
                {
                    0 => mixed.swap(from, to),
                    1 => drop(mixed.remove(from)),
                    2 => mixed.insert(to, words[from % words.len()]),
                    3 => mixed[from] = ["0", "-1", "$", "this", "0xFFFFFFFFFFFF", "\"\"", "1.5", "parent", "x"][dice.roll(9)],
                    4 => mixed[from] = ["{", "}", "(", ")", "<", ">", ";", "=", "[", "]", "::", "'", "\"", "/*"][dice.roll(14)],
                    _ => mixed[from] = ["*", "/", "%", "<<", "&", "!", "~", "? 1 :", ".", ",", "sizeof", "while"][dice.roll(12)],
                }
            }
            ran += usize::from(try_out(&mixed.concat(), dialect, &bytes));
        }
    }
    return ran;
}

#[test]
fn a_template_that_is_cut_off_or_mixed_up_ends_too()
{
    let begun = Instant::now();
    let ran = mix_up(0x1234_5678_9ABC_DEF1, 250);
    // Most are no templates any more, and enough still are for this to mean something.
    assert!(ran > 200, "{ran}");
    assert!(begun.elapsed() < Duration::from_secs(300), "{:?}", begun.elapsed());
}

#[test]
fn noise_is_no_template_and_no_reason_to_panic()
{
    let mut dice = Dice(0xDEAD_BEEF_CAFE_F00D);
    let marks: Vec<char> = "{}()[]<>;:,.=+-*/%&|^!~?$#\"'\\ \n\t09axz_@\u{e9}\u{1F600}\0".chars().collect();
    for round in 0..400
    {
        let text: String = (0..dice.roll(200)).map(|_| return marks[dice.roll(marks.len())]).collect();
        try_out(&text, if round % 2 == 0 { Dialect::Pattern } else { Dialect::Template }, &[1, 2, 3]);
    }
}
